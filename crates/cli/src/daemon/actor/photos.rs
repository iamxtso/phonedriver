use std::time::Instant;

use phonedriver_core::frame::CapturedFrame;
use serde_json::Value;

use super::*;
use crate::daemon::pictures::{Pictures, ShotRequest, same_view};
use std::time::Duration;

pub(super) struct ActivePhoto {
    pub(super) method: &'static str,
    pub(super) action: String,
    pub(super) step: Option<usize>,
    pub(super) device: String,
    pub(super) withheld: bool,
    pub(super) frame_gate: bool,
    pub(super) before: Option<CapturedFrame>,
    pub(super) missing_before: Option<String>,
}

pub(super) struct PhotoOutcome {
    pub(super) ok: bool,
    pub(super) changed: Option<bool>,
    pub(super) settled: Option<bool>,
    pub(super) timeout: bool,
    pub(super) nochange: Option<Value>,
    pub(super) stream_ended: bool,
}

pub(super) fn action_kind(action: &Action) -> String {
    match action {
        Action::Tap { .. } => "tap",
        Action::Gesture { .. } => "gesture",
        Action::Launch { .. } => "launch",
        Action::Open { .. } => "open",
        Action::Type { .. } => "type",
        Action::Press { .. } => "press",
        Action::Keys { .. } => "keys",
        Action::Clear { .. } => "clear",
        Action::Swipe { .. } => "swipe",
        Action::Drag { .. } => "drag",
        Action::Pinch { .. } => "pinch",
        Action::Scroll { .. } => "scroll",
        Action::Set { .. } => "set",
    }
    .to_string()
}

pub(super) fn action_withheld(action: &Action) -> bool {
    match action {
        Action::Type { secret, .. } => *secret,
        Action::Set { fields, .. } => fields.iter().any(|f| f.secret),
        _ => false,
    }
}

fn clocked_before(frame: &CapturedFrame, began: Instant, device: &dyn Device) -> bool {
    if frame.frame_ref.shown_by.is_some_and(|t| t <= began) {
        return true;
    }
    match (frame.frame_ref.device_us, device.device_clock()) {
        (Some(pts), Some(clock)) => clock.received <= began && pts <= clock.device_us,
        _ => false,
    }
}

pub(super) fn outcome_of<T>(
    result: &Result<T, Error>,
    changed: Option<bool>,
    settled: Option<bool>,
    nochange: Option<Value>,
) -> PhotoOutcome {
    match result {
        Ok(_) => PhotoOutcome {
            ok: true,
            changed,
            settled,
            timeout: settled == Some(false),
            nochange,
            stream_ended: false,
        },
        Err(e) => PhotoOutcome {
            ok: false,
            changed: None,
            settled: None,
            timeout: matches!(e, Error::Timeout { .. }),
            nochange: None,
            stream_ended: matches!(
                e,
                Error::DeviceGone { .. } | Error::Transport { .. } | Error::Interrupted { .. }
            ),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_after_refresh(
    device: Arc<dyn Device>,
    pictures: Arc<Pictures>,
    session: String,
    dir: String,
    n: u64,
    file: String,
    before: Arc<phonedriver_core::motion::Picture>,
    after_seq: u64,
) {
    pictures.begin_refresh(&dir, n as i64);
    tokio::spawn(async move {
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut rx = device.frames();
        loop {
            if let Some(frame) = device.latest_frame()
                && frame.frame_ref.seq > after_seq
                && !same_view(&before, &frame.thumb)
            {
                pictures.replace_after(&session, &dir, n, &file, frame);
                break;
            }
            if Instant::now() >= deadline {
                if let Some(frame) = device.latest_frame()
                    && frame.frame_ref.seq > after_seq
                {
                    pictures.replace_after(&session, &dir, n, &file, frame);
                }
                break;
            }
            match rx.as_mut() {
                Some(rx) => {
                    tokio::select! {
                        _ = rx.changed() => {}
                        _ = tokio::time::sleep(Duration::from_millis(50)) => {}
                    }
                }
                None => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
        pictures.end_refresh(&dir, n as i64);
    });
}

impl Actor {
    pub(super) fn photo_begin(
        &mut self,
        method: &'static str,
        action: String,
        withheld: bool,
        frame_gate: bool,
    ) -> bool {
        if !self.pictures_store.enabled() || self.photo.is_some() {
            return false;
        }
        self.photo = Some(ActivePhoto {
            method,
            action,
            step: self.photo_step,
            device: self.id.clone(),
            withheld,
            frame_gate,
            before: None,
            missing_before: None,
        });
        true
    }

    pub(super) async fn photo_capture_before(&mut self) {
        let Some(ph) = self.photo.as_ref() else {
            return;
        };
        if ph.withheld || ph.before.is_some() || ph.missing_before.is_some() {
            return;
        }
        let began = Instant::now();
        let Some(device) = self.device().ok() else {
            if let Some(ph) = self.photo.as_mut() {
                ph.missing_before = Some("stream_ended".to_string());
            }
            return;
        };
        let mut picked = None;
        let mut reason = "no_frame";
        if let Some(frame) = device.latest_frame() {
            if clocked_before(&frame, began, &*device) {
                picked = Some(frame);
            } else {
                reason = "freshness_unproven";
            }
        }
        if picked.is_none() {
            let shot = device.fresh_frame().await;
            let fresh_at = Instant::now();
            match shot {
                Ok(frame) if clocked_before(&frame, fresh_at, &*device) => {
                    picked = Some(frame);
                }
                Err(Error::DeviceGone { .. } | Error::Interrupted { .. }) => {
                    reason = "stream_ended";
                }
                _ => {}
            }
        }
        let (frame, missing) = match picked {
            Some(frame) => (Some(frame), None),
            None => (None, Some(reason.to_string())),
        };
        if let Some(ph) = self.photo.as_mut() {
            ph.before = frame;
            ph.missing_before = missing;
        }
    }

    pub(super) fn photo_finish(&mut self, outcome: PhotoOutcome) {
        let Some(ph) = self.photo.take() else {
            return;
        };
        let device = self.device().ok();
        let after = if ph.withheld || outcome.stream_ended {
            None
        } else {
            device.as_ref().and_then(|d| d.latest_frame())
        };
        let missing_after = if ph.withheld {
            None
        } else if outcome.stream_ended {
            Some("stream_ended".to_string())
        } else if after.is_none() {
            Some(
                if outcome.timeout {
                    "timeout"
                } else {
                    "no_frame"
                }
                .to_string(),
            )
        } else {
            None
        };
        let missing_before = if ph.withheld {
            None
        } else if ph.before.is_none() {
            Some(
                ph.missing_before
                    .clone()
                    .unwrap_or_else(|| "not_captured".to_string()),
            )
        } else {
            None
        };
        let (changed, status, store) = if ph.withheld {
            (outcome.changed, "withheld", false)
        } else if outcome.ok {
            if ph.frame_gate {
                if let (Some(before), Some(after)) = (&ph.before, &after) {
                    if !same_view(&before.thumb, &after.thumb) {
                        (Some(true), "stored", true)
                    } else {
                        (Some(false), "unchanged", false)
                    }
                } else if ph.before.is_some() || after.is_some() {
                    (None, "stored", true)
                } else {
                    (None, "missing", false)
                }
            } else if outcome.timeout {
                (
                    outcome.changed,
                    "timeout",
                    ph.before.is_some() || after.is_some(),
                )
            } else if outcome.changed == Some(true) {
                if ph.before.is_some() || after.is_some() {
                    (Some(true), "stored", true)
                } else {
                    (Some(true), "missing", false)
                }
            } else if outcome.changed == Some(false) {
                (Some(false), "unchanged", false)
            } else {
                (None, "missing", false)
            }
        } else {
            let status = if outcome.timeout { "timeout" } else { "failed" };
            (
                outcome.changed,
                status,
                ph.before.is_some() || after.is_some(),
            )
        };
        let stale_after = outcome.ok
            && !ph.withheld
            && !ph.frame_gate
            && !outcome.timeout
            && changed == Some(true)
            && ph
                .before
                .as_ref()
                .zip(after.as_ref())
                .is_some_and(|(b, a)| same_view(&b.thumb, &a.thumb));
        let before_thumb = ph.before.as_ref().map(|b| b.thumb.clone());
        let after_seq = after.as_ref().map(|a| a.frame_ref.seq).unwrap_or(0);
        let pass_frames = store;
        let req = ShotRequest {
            session: self.session_name.clone(),
            method: ph.method,
            action: ph.action,
            step: ph.step,
            device: ph.device,
            status,
            ok: outcome.ok,
            changed,
            settled: outcome.settled,
            timeout: outcome.timeout,
            nochange: outcome.nochange,
            withheld: ph.withheld.then_some("secret"),
            before: if pass_frames { ph.before.clone() } else { None },
            after: if pass_frames { after } else { None },
            missing_before,
            missing_after,
        };
        if let Some(record) = self.pictures_store.submit(req) {
            if stale_after
                && let (Some(device), Some(before), Some(dir), Some(n), Some(file)) = (
                    device,
                    before_thumb,
                    record["session"].as_str().map(str::to_string),
                    record["n"].as_u64(),
                    record["after"]["file"].as_str().map(str::to_string),
                )
            {
                spawn_after_refresh(
                    device,
                    self.pictures_store.clone(),
                    self.session_name.clone(),
                    dir,
                    n,
                    file,
                    before,
                    after_seq,
                );
            }
            self.shots.push(record);
        }
    }

    pub(super) fn photo_finish_gate<T>(&mut self, result: &Result<T, Error>) {
        let outcome = match result {
            Ok(_) => PhotoOutcome {
                ok: true,
                changed: None,
                settled: None,
                timeout: false,
                nochange: None,
                stream_ended: false,
            },
            Err(e) => PhotoOutcome {
                ok: false,
                changed: None,
                settled: None,
                timeout: matches!(e, Error::Timeout { .. }),
                nochange: None,
                stream_ended: matches!(
                    e,
                    Error::DeviceGone { .. } | Error::Transport { .. } | Error::Interrupted { .. }
                ),
            },
        };
        self.photo_finish(outcome);
    }
}
