use std::sync::Arc;
use std::time::Duration;

use phonedriver::daemon::{Config, Daemon, socket};
use phonedriver_core::testing::FakeDevice;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, ReadHalf, WriteHalf};

use crate::fakes::{OneDevice, field_tree, tree};

struct Conn {
    read: tokio::io::Lines<BufReader<ReadHalf<socket::Stream>>>,
    write: WriteHalf<socket::Stream>,
    next: u64,
}

impl Conn {
    async fn open(path: &std::path::Path) -> Conn {
        let (read, write) = tokio::io::split(socket::connect(path).await.unwrap());
        let mut conn = Conn {
            read: BufReader::new(read).lines(),
            write,
            next: 1,
        };
        conn.call(
            "hello",
            json!({"version": env!("CARGO_PKG_VERSION"), "client": "live"}),
        )
        .await;
        conn
    }

    async fn send(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next;
        self.next += 1;
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.write
            .write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
        id
    }

    async fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params).await;
        loop {
            let v = self.line().await;
            if v["id"] == json!(id) {
                return v;
            }
        }
    }

    async fn line(&mut self) -> Value {
        let line = tokio::time::timeout(Duration::from_secs(10), self.read.next_line())
            .await
            .expect("the daemon said nothing for 10 s")
            .unwrap()
            .expect("the daemon closed the connection");
        serde_json::from_str(&line).unwrap()
    }
}

pub(crate) struct Served {
    pub(crate) daemon: Arc<Daemon>,
    pub(crate) path: std::path::PathBuf,
    _home: tempfile::TempDir,
}

impl Served {
    pub(crate) fn home(&self) -> &std::path::Path {
        self._home.path()
    }
}

pub(crate) async fn served(device: Arc<dyn phonedriver_core::device::Device>) -> Served {
    served_with(Arc::new(OneDevice(device))).await
}

pub(crate) async fn served_with(source: Arc<dyn phonedriver::daemon::DeviceSource>) -> Served {
    let home = tempfile::tempdir().unwrap();
    let path = if cfg!(windows) {
        let scope = home.path().file_name().unwrap().to_string_lossy();
        std::path::PathBuf::from(format!(
            r"\\.\pipe\phonedriver-watch-{}-{scope}",
            std::process::id()
        ))
    } else {
        home.path().join("run").join("d.sock")
    };
    let daemon = Daemon::new(
        source,
        Config {
            home: phonedriver_core::home::Roots::isolated(home.path()),
        },
    );
    let listener = socket::listen(&path).await.unwrap();
    tokio::spawn(daemon.clone().serve_on(listener));
    Served {
        daemon,
        path,
        _home: home,
    }
}

pub(crate) fn fake(labels: &[&str]) -> Arc<dyn phonedriver_core::device::Device> {
    Arc::new(FakeDevice::new(vec![tree(labels)]))
}

pub(crate) fn tap(label: &str) -> Value {
    json!({"action": {"kind": "tap", "target": {"text": label}}})
}

#[tokio::test]
async fn typed_secret_text_never_reaches_a_watcher() {
    let s = served(Arc::new(FakeDevice::new(vec![field_tree("", false)]))).await;
    let mut watcher = Conn::open(&s.path).await;
    watcher.call("watch", json!({})).await;
    let secret = "Ty0mW4zR8nB3c";
    s.daemon
        .call(
            "agent",
            "act",
            json!({"action": {"kind": "type", "text": secret, "into": {"text": "Field"}, "secret": true}}),
        )
        .await
        .unwrap();
    s.daemon.call("agent", "snapshot", json!({})).await.unwrap();
    let mut seen = String::new();
    for _ in 0..4 {
        seen.push_str(&watcher.line().await.to_string());
    }
    assert!(seen.contains("\"phase\":\"start\""), "{seen}");
    assert!(seen.contains("secret"), "{seen}");
    assert!(
        !seen.contains(secret),
        "a watcher was told the secret: {seen}"
    );
}
