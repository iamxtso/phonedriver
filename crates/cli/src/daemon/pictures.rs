use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use phonedriver_core::frame::CapturedFrame;
use phonedriver_core::motion::Picture;
use phonedriver_core::store;
use phonedriver_video::image::encode_png;
use serde_json::{Value, json};

pub const BUDGET_BYTES: u64 = store::PICTURE_BUDGET_BYTES;
const SAME_SAMPLES: usize = 4;
const SAME_LEVELS: u8 = 12;

pub fn same_view(a: &Picture, b: &Picture) -> bool {
    if (a.cols, a.rows) != (b.cols, b.rows) || a.luma.len() != b.luma.len() {
        return false;
    }
    let mut differing = 0usize;
    for (&x, &y) in a.luma.iter().zip(&b.luma) {
        if x.abs_diff(y) > SAME_LEVELS {
            differing += 1;
            if differing > SAME_SAMPLES {
                return false;
            }
        }
    }
    true
}

pub struct ShotRequest {
    pub session: String,
    pub method: &'static str,
    pub action: String,
    pub step: Option<usize>,
    pub device: String,
    pub status: &'static str,
    pub ok: bool,
    pub changed: Option<bool>,
    pub settled: Option<bool>,
    pub timeout: bool,
    pub nochange: Option<Value>,
    pub withheld: Option<&'static str>,
    pub before: Option<CapturedFrame>,
    pub after: Option<CapturedFrame>,
    pub missing_before: Option<String>,
    pub missing_after: Option<String>,
}

struct SessionState {
    dir: String,
    next: u64,
    last: Option<(Arc<Picture>, String)>,
}

struct WriteFile {
    side: &'static str,
    name: String,
    frame: Arc<phonedriver_core::frame::Frame>,
    seq: u64,
    pts_us: Option<u64>,
}

enum Job {
    Submit {
        picture_session: String,
        action_session: String,
        n: i64,
        files: Vec<WriteFile>,
    },
    ReplaceAfter {
        picture_session: String,
        n: i64,
        file: String,
        frame: Arc<phonedriver_core::frame::Frame>,
        seq: u64,
        pts_us: Option<u64>,
    },
}

struct Pending {
    jobs: usize,
    failed: bool,
    claimed: bool,
}

type Key = (String, i64);

pub struct Pictures {
    home: phonedriver_core::home::Roots,
    enabled: bool,
    tx: Option<Sender<Job>>,
    pending: Arc<(Mutex<usize>, Condvar)>,
    in_flight: Arc<Mutex<HashMap<Key, Pending>>>,
    sessions: Mutex<HashMap<String, SessionState>>,
}

fn finish_job(
    home: &phonedriver_core::home::Roots,
    in_flight: &Mutex<HashMap<Key, Pending>>,
    key: &Key,
    ok: bool,
) {
    let mut map = in_flight.lock().unwrap_or_else(|e| e.into_inner());
    let Some(entry) = map.get_mut(key) else {
        return;
    };
    entry.jobs = entry.jobs.saturating_sub(1);
    entry.failed |= !ok;
    if entry.jobs == 0 && entry.claimed {
        let state = if entry.failed {
            "write_failed"
        } else {
            "sealed"
        };
        if let Err(e) = store::finish_evidence(home, &key.0, key.1, state) {
            eprintln!("evidence: {e}");
        }
        map.remove(key);
    }
}

impl Pictures {
    pub fn new(home: phonedriver_core::home::Roots, enabled: bool) -> Pictures {
        let _ = store::prune_pictures(&home);
        let pending = Arc::new((Mutex::new(0usize), Condvar::new()));
        let in_flight: Arc<Mutex<HashMap<Key, Pending>>> = Arc::new(Mutex::new(HashMap::new()));
        let tx = enabled.then(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            let home2 = home.clone();
            let pending2 = pending.clone();
            let in_flight2 = in_flight.clone();
            std::thread::Builder::new()
                .name("pictures".into())
                .spawn(move || {
                    for job in rx {
                        let (key, ok) = match job {
                            Job::Submit {
                                picture_session,
                                action_session,
                                n,
                                files,
                            } => {
                                let mut ok = true;
                                for file in files {
                                    let Some(bytes) = encode_png(&file.frame, 1.0).ok() else {
                                        ok = false;
                                        continue;
                                    };
                                    let Some(sha) = store::put_blob(&home2, "picture", &bytes).ok()
                                    else {
                                        ok = false;
                                        continue;
                                    };
                                    if store::update_action_side(
                                        &home2,
                                        &picture_session,
                                        n,
                                        file.side,
                                        &sha,
                                        &file.name,
                                        bytes.len() as i64,
                                        Some(file.seq as i64),
                                        file.pts_us.map(|v| v as i64),
                                    )
                                    .is_err()
                                    {
                                        ok = false;
                                    }
                                }
                                let _ = action_session;
                                let _ = store::prune_pictures(&home2);
                                ((picture_session, n), ok)
                            }
                            Job::ReplaceAfter {
                                picture_session,
                                n,
                                file,
                                frame,
                                seq,
                                pts_us,
                            } => {
                                let replaced = encode_png(&frame, 1.0)
                                    .ok()
                                    .and_then(|bytes| {
                                        store::put_blob(&home2, "picture", &bytes)
                                            .ok()
                                            .map(|sha| (bytes, sha))
                                    })
                                    .and_then(|(bytes, sha)| {
                                        store::update_action_side(
                                            &home2,
                                            &picture_session,
                                            n,
                                            "after",
                                            &sha,
                                            &file,
                                            bytes.len() as i64,
                                            Some(seq as i64),
                                            pts_us.map(|v| v as i64),
                                        )
                                        .ok()
                                    })
                                    .is_some();
                                if !replaced {
                                    let _ = store::clear_action_side(
                                        &home2,
                                        &picture_session,
                                        n,
                                        "after",
                                    );
                                }
                                let _ = store::prune_pictures(&home2);
                                ((picture_session, n), replaced)
                            }
                        };
                        finish_job(&home2, &in_flight2, &key, ok);
                        let (lock, cv) = &*pending2;
                        let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
                        *count = count.saturating_sub(1);
                        cv.notify_all();
                    }
                })
                .ok();
            tx
        });
        Pictures {
            home,
            enabled,
            tx,
            pending,
            in_flight,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    fn begin_job(&self, picture_session: &str, n: i64) {
        let mut map = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        map.entry((picture_session.to_string(), n))
            .or_insert(Pending {
                jobs: 0,
                failed: false,
                claimed: false,
            })
            .jobs += 1;
    }

    pub fn begin_refresh(&self, picture_session: &str, n: i64) {
        self.begin_job(picture_session, n);
    }

    pub fn end_refresh(&self, picture_session: &str, n: i64) {
        let key = (picture_session.to_string(), n);
        finish_job(&self.home, &self.in_flight, &key, true);
    }

    pub fn is_active(&self, picture_session: &str, n: i64) -> bool {
        self.in_flight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&(picture_session.to_string(), n))
            .is_some_and(|entry| entry.jobs > 0)
    }

    pub fn record_evidence(
        &self,
        picture_session: &str,
        n: i64,
        record: impl FnOnce(&'static str) -> Option<i64>,
    ) -> Option<i64> {
        let key = (picture_session.to_string(), n);
        let mut map = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        let state = match map.get_mut(&key) {
            Some(entry) => {
                entry.claimed = true;
                if entry.jobs > 0 {
                    "pending"
                } else if entry.failed {
                    "write_failed"
                } else {
                    "sealed"
                }
            }
            None => "sealed",
        };
        let id = record(state);
        if state != "pending" || id.is_none() {
            map.remove(&key);
        }
        id
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn submit(&self, req: ShotRequest) -> Option<Value> {
        if !self.enabled {
            return None;
        }
        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let st = sessions
            .entry(req.session.clone())
            .or_insert_with(|| SessionState {
                dir: ulid::Ulid::generate().to_string(),
                next: 0,
                last: None,
            });
        st.next += 1;
        let n = st.next;
        let dir = st.dir.clone();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let mut line = json!({
            "n": n,
            "t": now,
            "method": req.method,
            "action": req.action,
            "session": dir,
            "device": req.device,
            "status": req.status,
            "ok": req.ok,
            "changed": req.changed,
            "settled": req.settled,
            "timeout": req.timeout,
        });
        if let Some(step) = req.step {
            line["step"] = json!(step);
        }
        if let Some(nc) = req.nochange {
            line["nochange"] = nc;
        }
        if let Some(w) = req.withheld {
            line["withheld"] = json!(w);
        }
        if let Some(reason) = &req.missing_before {
            line["missing_before"] = json!(reason);
        }
        if let Some(reason) = &req.missing_after {
            line["missing_after"] = json!(reason);
        }
        let mut files = Vec::new();
        let mut before_meta = Value::Null;
        let mut after_meta = Value::Null;
        if req.withheld.is_none() && matches!(req.status, "stored" | "timeout" | "failed") {
            if let Some(before) = &req.before {
                let (file, _fresh) = match &st.last {
                    Some((thumb, file)) if same_view(thumb, &before.thumb) => (file.clone(), false),
                    _ => (format!("{n:06}-before.png"), true),
                };
                files.push(WriteFile {
                    side: "before",
                    name: file.clone(),
                    frame: before.frame.clone(),
                    seq: before.frame_ref.seq,
                    pts_us: before.frame_ref.device_us,
                });
                before_meta = json!({
                    "file": file,
                    "seq": before.frame_ref.seq,
                    "pts_us": before.frame_ref.device_us,
                });
            }
            if let Some(after) = &req.after {
                let (file, _fresh) = match &st.last {
                    Some((thumb, file)) if same_view(thumb, &after.thumb) => (file.clone(), false),
                    _ => (format!("{n:06}-after.png"), true),
                };
                files.push(WriteFile {
                    side: "after",
                    name: file.clone(),
                    frame: after.frame.clone(),
                    seq: after.frame_ref.seq,
                    pts_us: after.frame_ref.device_us,
                });
                after_meta = json!({
                    "file": file,
                    "seq": after.frame_ref.seq,
                    "pts_us": after.frame_ref.device_us,
                });
            }
            if after_meta.is_object()
                && let Some(file) = after_meta["file"].as_str()
                && let Some(after) = &req.after
            {
                st.last = Some((after.thumb.clone(), file.to_string()));
            } else if before_meta.is_object()
                && let Some(file) = before_meta["file"].as_str()
                && let Some(before) = &req.before
            {
                st.last = Some((before.thumb.clone(), file.to_string()));
            }
        }
        line["before"] = before_meta.clone();
        line["after"] = after_meta.clone();
        let record = line.clone();
        let before_sha = None;
        let after_sha = None;
        if let Err(e) = store::insert_action(
            &self.home,
            &store::ActionInput {
                t_ms: now as i64,
                session: &req.session,
                picture_session: &dir,
                device: &req.device,
                method: req.method,
                action: &req.action,
                n: n as i64,
                status: req.status,
                ok: req.ok,
                changed: req.changed,
                settled: req.settled,
                timeout: req.timeout,
                nochange: line.get("nochange").filter(|v| !v.is_null()),
                step: req.step.map(|v| v as i64),
                missing_before: line.get("missing_before").and_then(Value::as_str),
                missing_after: line.get("missing_after").and_then(Value::as_str),
                withheld: req.withheld,
                before_name: before_meta["file"].as_str(),
                after_name: after_meta["file"].as_str(),
                before_sha256: before_sha,
                after_sha256: after_sha,
                before_seq: before_meta["seq"].as_i64(),
                before_pts_us: before_meta["pts_us"].as_i64(),
                after_seq: after_meta["seq"].as_i64(),
                after_pts_us: after_meta["pts_us"].as_i64(),
            },
        ) {
            eprintln!("pictures: {e}");
            return None;
        }
        if let Some(tx) = &self.tx {
            let (lock, _) = &*self.pending;
            {
                let mut n = lock.lock().unwrap_or_else(|e| e.into_inner());
                *n += 1;
            }
            self.begin_job(&dir, n as i64);
            if tx
                .send(Job::Submit {
                    picture_session: dir.clone(),
                    action_session: req.session,
                    n: n as i64,
                    files,
                })
                .is_err()
            {
                let key = (dir.clone(), n as i64);
                finish_job(&self.home, &self.in_flight, &key, false);
                let (lock, cv) = &*self.pending;
                let mut n = lock.lock().unwrap_or_else(|e| e.into_inner());
                *n = n.saturating_sub(1);
                cv.notify_all();
            }
        }
        Some(record)
    }

    pub fn replace_after(
        &self,
        session: &str,
        dir: &str,
        n: u64,
        file: &str,
        frame: CapturedFrame,
    ) {
        if !self.enabled {
            return;
        }
        {
            let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(st) = sessions.get_mut(session)
                && st.last.as_ref().is_some_and(|(_, f)| f == file)
            {
                st.last = Some((frame.thumb.clone(), file.to_string()));
            }
        }
        let Some(tx) = &self.tx else {
            return;
        };
        let (lock, _) = &*self.pending;
        {
            let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
            *count += 1;
        }
        self.begin_job(dir, n as i64);
        if tx
            .send(Job::ReplaceAfter {
                picture_session: dir.to_string(),
                n: n as i64,
                file: file.to_string(),
                frame: frame.frame.clone(),
                seq: frame.frame_ref.seq,
                pts_us: frame.frame_ref.device_us,
            })
            .is_err()
        {
            let key = (dir.to_string(), n as i64);
            finish_job(&self.home, &self.in_flight, &key, false);
            let (lock, cv) = &*self.pending;
            let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
            *count = count.saturating_sub(1);
            cv.notify_all();
        }
    }

    pub fn flush(&self) {
        let (lock, cv) = &*self.pending;
        let mut n = lock.lock().unwrap_or_else(|e| e.into_inner());
        while *n > 0 {
            n = cv.wait(n).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub fn close(&self, session: &str) {
        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(session);
    }

    pub fn attach(&self, entry: &mut Value) {
        let Some(session) = entry["session"].as_str().map(str::to_string) else {
            return;
        };
        let Some(n) = entry["n"].as_i64() else {
            return;
        };
        for side in ["before", "after"] {
            if entry[side]["file"].is_null() {
                continue;
            }
            let read = store::action_sha(&self.home, &session, n, side).map_or_else(
                || Err("no blob reference".to_string()),
                |sha| store::get_blob(&self.home, &sha),
            );
            match read {
                Ok(bytes) => {
                    entry[format!("{side}_png")] =
                        json!(base64::engine::general_purpose::STANDARD.encode(bytes));
                }
                Err(_) => {
                    entry[format!("missing_{side}")] = json!("file_missing");
                }
            }
        }
    }
}
