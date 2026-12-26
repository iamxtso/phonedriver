//! The remote pairing a computer without Xcode keeps for a device on Wi-Fi (architecture 7.1, decision D103). Made
//! once over the cable, it opens a tunnel to the developer services that lockdown closes over the network.

use std::net::{IpAddr, SocketAddr, SocketAddrV6};
use std::time::Duration;

use idevice::remote_pairing::errors::RemotePairingError;
use idevice::remote_pairing::{
    PeerDevice, RemotePairingClient, RemotePairingLockdownService, RpPairingFile, RpPairingSocket,
    connect_tls_psk_tunnel_native,
};
use idevice::rsd::RsdHandshake;
use idevice::{IdeviceError, IdeviceService};
use phonedriver_core::error::{Error, UserAction};
use tokio::net::TcpStream;

use crate::transport::{self, Attached, Tunnel};

/// What a device announces on the network once a computer has paired with it this way.
pub const SERVICE: &str = "_remotepairing._tcp.local.";

/// Over the cable the device asks for a pairing code and shows none. It accepts this one, the code idevice sends
/// when a device asks for consent instead (iPhone17,5, iOS 26.5, 2026-11-20).
const CODE: &str = "000000";

fn key_name(udid: &str) -> Result<String, Error> {
    transport::file_udid(udid).map(str::to_string)
}

/// The record `pair` kept for `udid`.
pub fn read(
    home: &(impl phonedriver_core::home::Home + ?Sized),
    udid: &str,
) -> Option<RpPairingFile> {
    let key = key_name(udid).ok()?;
    let bytes = phonedriver_core::store::wifi_pairing_get(home, &key).ok()??;
    RpPairingFile::from_bytes(&bytes).ok()
}

/// The key that tells the device's announcements apart, from the record `pair` kept for `udid`.
pub fn key(home: &(impl phonedriver_core::home::Home + ?Sized), udid: &str) -> Option<Vec<u8>> {
    read(home, udid)?.alt_irk().map(<[u8]>::to_vec)
}

fn write(
    home: &(impl phonedriver_core::home::Home + ?Sized),
    udid: &str,
    record: &RpPairingFile,
) -> Result<(), Error> {
    let key = key_name(udid)?;
    phonedriver_core::store::wifi_pairing_put(home, &key, &record.to_bytes()).map_err(|e| {
        Error::Transport {
            detail: format!("cannot write wifi pairing: {e}"),
        }
    })
}

/// Deletes the record kept for `udid`, if there is one.
pub fn forget(
    home: &(impl phonedriver_core::home::Home + ?Sized),
    udid: &str,
) -> Result<(), Error> {
    let key = key_name(udid)?;
    phonedriver_core::store::wifi_pairing_forget(home, &key).map_err(|e| Error::Transport {
        detail: format!("cannot delete wifi pairing: {e}"),
    })
}

/// Whether a `SERVICE` announcement with this `identifier` and `auth_tag` comes from the device whose record holds
/// `key`.
pub fn announced_by(key: &[u8], identifier: &str, auth_tag: &str) -> bool {
    PeerDevice::validate_auth_tag(key, identifier, auth_tag)
}

pub fn socket_addr(addr: IpAddr, scope: Option<u32>, port: u16) -> SocketAddr {
    match (addr, scope) {
        (IpAddr::V6(v6), Some(scope)) => SocketAddr::V6(SocketAddrV6::new(v6, port, 0, scope)),
        _ => SocketAddr::new(addr, port),
    }
}

/// Pairs with the device's `remotepairingdeviced` over the cable and keeps the record in `home`. A record that still
/// verifies is kept; one without the device's public key (made before 0.1.7) cannot verify the device, so the cable
/// pairs again and the new record holds the key. The cable pairing already trusts this computer, so nothing shows on
/// the device.
pub async fn pair(
    device: &Attached,
    home: &(impl phonedriver_core::home::Home + ?Sized),
) -> Result<(), Error> {
    let id = format!("ios:{}", device.udid);
    let lost = |e| transport::classify(&id, &e);
    let provider = device.provider().await.map_err(lost)?;
    let socket = transport::lockdown_service(
        provider.as_ref(),
        RemotePairingLockdownService::service_name(),
    )
    .await
    .map_err(lost)?;
    let mut client = RemotePairingLockdownService::new(socket)
        .into_client(transport::LABEL)
        .map_err(lost)?;
    let mut record =
        read(home, &device.udid).unwrap_or_else(|| RpPairingFile::generate(transport::LABEL));
    client
        .connect(&mut record, || async { CODE.to_string() })
        .await
        .map_err(lost)?;
    write(home, &device.udid, &record)
}

/// Opens the tunnel through the remote pairing service the device `udid` announces at `addr`, and its RSD service
/// list, or fails after `transport::ANSWER_WITHIN`. It only verifies the record: a new pairing needs the cable.
/// Pair-verify checks that the peer signs with the device's key from the record before this computer signs anything
/// (decision D106), so a record without that key asks for the cable before connecting.
pub async fn open(
    udid: &str,
    addr: SocketAddr,
    record: &mut RpPairingFile,
) -> Result<Tunnel, Error> {
    open_within(transport::ANSWER_WITHIN, udid, addr, record).await
}

async fn open_within(
    limit: Duration,
    udid: &str,
    addr: SocketAddr,
    record: &mut RpPairingFile,
) -> Result<Tunnel, Error> {
    if record.device_public_key.is_none() {
        return Err(Error::NeedsUser {
            action: UserAction::PairForWifi,
        });
    }
    transport::answered_within(limit, udid, async {
        tunnel(addr, record)
            .await
            .map_err(|e| refused(udid, addr, e))
    })
    .await
}

fn refused(udid: &str, addr: SocketAddr, e: IdeviceError) -> Error {
    match e {
        IdeviceError::RemotePairing(RemotePairingError::NoDeviceKey) => Error::NeedsUser {
            action: UserAction::PairForWifi,
        },
        IdeviceError::RemotePairing(RemotePairingError::DeviceNotVerified) => Error::Transport {
            detail: format!(
                "ios:{udid}: what answers at {addr} did not prove it is the device this computer paired with, so nothing was sent to it; if it is that device, plug it in, unlock it and run `phonedriver wifi on` again"
            ),
        },
        e => transport::classify(&format!("ios:{udid}"), &e),
    }
}

/// The software TCP stack is set up the way idevice's `CoreDeviceProxy::create_software_tunnel` sets it up for the
/// cable.
async fn tunnel(addr: SocketAddr, record: &mut RpPairingFile) -> Result<Tunnel, IdeviceError> {
    let stream = TcpStream::connect(addr).await?;
    let mut client = RemotePairingClient::new(RpPairingSocket::new(stream), transport::LABEL);
    client.attempt_pair_verify().await?;
    client.validate_pairing(record).await?;
    let mut listener = addr;
    listener.set_port(client.create_tcp_listener().await?);
    let tunnel =
        connect_tls_psk_tunnel_native(TcpStream::connect(listener).await?, client.encryption_key())
            .await?;
    let info = tunnel.info.clone();
    let mut adapter = idevice::tcp::adapter::Adapter::new(
        Box::new(tunnel.into_inner()),
        info.client_address.parse()?,
        info.server_address.parse()?,
    );
    adapter.set_mss((info.mtu as usize).saturating_sub(60));
    let mut adapter = adapter.to_async_handle();
    let stream = adapter.connect(info.server_rsd_port).await?;
    let rsd = RsdHandshake::new(stream).await?;
    Ok(Tunnel { adapter, rsd })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    const KEY: [u8; 16] = [7; 16];

    #[test]
    fn a_peer_that_does_not_prove_it_is_the_paired_device_is_named_as_such() {
        let addr: SocketAddr = "192.168.1.20:49152".parse().unwrap();
        let e = refused(
            "A",
            addr,
            IdeviceError::RemotePairing(RemotePairingError::DeviceNotVerified),
        );
        let Error::Transport { detail } = &e else {
            panic!("{e:?}")
        };
        assert!(detail.starts_with("ios:A: "), "{detail}");
        assert!(detail.contains("192.168.1.20:49152"), "{detail}");
        assert!(detail.contains("phonedriver wifi on"), "{detail}");
        assert_eq!(
            refused(
                "A",
                addr,
                IdeviceError::RemotePairing(RemotePairingError::NoDeviceKey)
            ),
            Error::NeedsUser {
                action: UserAction::PairForWifi
            }
        );
    }

    #[test]
    fn a_udid_with_other_characters_never_becomes_a_path() {
        let home = tempfile::tempdir().unwrap();
        let record = RpPairingFile::generate("phonedriver");
        for udid in ["../A", "A/B", "", "A.plist", "A\\B"] {
            assert!(write(home.path(), udid, &record).is_err(), "{udid}");
            assert!(read(home.path(), udid).is_none(), "{udid}");
            assert!(forget(home.path(), udid).is_err(), "{udid}");
        }
        assert!(write(home.path(), "00008110-000000000000001E", &record).is_ok());
        assert!(!home.path().join("A.plist").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_record_is_replaced_whole_only_when_it_changed_and_is_left_for_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let mut record = RpPairingFile::generate("phonedriver");
        record.alt_irk = Some(KEY.to_vec());
        write(home.path(), "A", &record).unwrap();
        let db = phonedriver_core::home::store_db(home.path());
        assert_eq!(
            std::fs::metadata(&db).unwrap().permissions().mode() & 0o777,
            0o600
        );
        write(home.path(), "A", &record).unwrap();
        assert_eq!(
            read(home.path(), "A").unwrap().alt_irk(),
            Some(KEY.as_slice())
        );
        record.device_public_key = Some([3; 32]);
        write(home.path(), "A", &record).unwrap();
        assert_eq!(
            read(home.path(), "A").unwrap().device_public_key,
            Some([3; 32])
        );
        assert_eq!(
            std::fs::metadata(&db).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let conn = phonedriver_core::store::open(home.path()).unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT count(*) FROM wifi_pairings WHERE udid = 'A'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
}
