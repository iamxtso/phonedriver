use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use phonedriver_core::frame::CapturedFrame;
use phonedriver_core::motion::Picture;
use phonedriver_video::image::encode_png;
use serde_json::{Value, json};

pub const BUDGET_BYTES: u64 = 256 << 20;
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
    name: String,
    frame: Arc<phonedriver_core::frame::Frame>,
}

enum Job {
    Submit {
        dir: String,
        manifest: Value,
        files: Vec<WriteFile>,
    },
    ReplaceAfter {
        dir: String,
        n: u64,
        file: String,
        frame: Arc<phonedriver_core::frame::Frame>,
        seq: u64,
        pts_us: Option<u64>,
    },
}

pub struct Pictures {
    root: PathBuf,
    enabled: bool,
    tx: Option<Sender<Job>>,
    pending: Arc<(Mutex<usize>, Condvar)>,
    sessions: Mutex<HashMap<String, SessionState>>,
}

impl Pictures {
    pub fn new(home: PathBuf, enabled: bool) -> Pictures {
        let root = home.join("pictures");
        let pending = Arc::new((Mutex::new(0usize), Condvar::new()));
        let tx = enabled.then(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            let root2 = root.clone();
            let pending2 = pending.clone();
            std::thread::Builder::new()
                .name("pictures".into())
                .spawn(move || {
                    for job in rx {
                        match job {
                            Job::Submit {
                                dir,
                                manifest,
                                files,
                            } => {
                                write_job(&root2, &dir, &manifest, &files);
                                prune(&root2, &dir, BUDGET_BYTES);
                            }
                            Job::ReplaceAfter {
                                dir,
                                n,
                                file,
                                frame,
                                seq,
                                pts_us,
                            } => {
                                replace_after(&root2, &dir, n, &file, &frame, seq, pts_us);
                                prune(&root2, &dir, BUDGET_BYTES);
                            }
                        }
                        let (lock, cv) = &*pending2;
                        let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
                        *count = count.saturating_sub(1);
                        cv.notify_all();
                    }
                })
                .ok();
            tx
        });
        if enabled {
            prune(&root, "", BUDGET_BYTES);
        }
        Pictures {
            root,
            enabled,
            tx,
            pending,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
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
        if req.withheld.is_none()
            && matches!(req.status, "stored" | "timeout" | "failed" | "missing")
        {
            if let Some(before) = &req.before {
                let (file, fresh) = match &st.last {
                    Some((thumb, file)) if same_view(thumb, &before.thumb) => (file.clone(), false),
                    _ => (format!("{n:06}-before.png"), true),
                };
                if fresh {
                    files.push(WriteFile {
                        name: file.clone(),
                        frame: before.frame.clone(),
                    });
                }
                before_meta = json!({
                    "file": file,
                    "seq": before.frame_ref.seq,
                    "pts_us": before.frame_ref.device_us,
                });
                if let Some(reason) = req.missing_before {
                    line["missing_before"] = json!(reason);
                }
            } else if let Some(reason) = &req.missing_before {
                line["missing_before"] = json!(reason);
            }
            if let Some(after) = &req.after {
                let (file, fresh) = match &st.last {
                    Some((thumb, file)) if same_view(thumb, &after.thumb) => (file.clone(), false),
                    _ => (format!("{n:06}-after.png"), true),
                };
                if fresh {
                    files.push(WriteFile {
                        name: file.clone(),
                        frame: after.frame.clone(),
                    });
                }
                after_meta = json!({
                    "file": file,
                    "seq": after.frame_ref.seq,
                    "pts_us": after.frame_ref.device_us,
                });
                if let Some(reason) = req.missing_after {
                    line["missing_after"] = json!(reason);
                }
            } else if let Some(reason) = &req.missing_after {
                line["missing_after"] = json!(reason);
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
        line["before"] = before_meta;
        line["after"] = after_meta;
        let record = line.clone();
        if let Some(tx) = &self.tx {
            let (lock, _) = &*self.pending;
            {
                let mut n = lock.lock().unwrap_or_else(|e| e.into_inner());
                *n += 1;
            }
            if tx
                .send(Job::Submit {
                    dir,
                    manifest: line,
                    files,
                })
                .is_err()
            {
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
        if tx
            .send(Job::ReplaceAfter {
                dir: dir.to_string(),
                n,
                file: file.to_string(),
                frame: frame.frame.clone(),
                seq: frame.frame_ref.seq,
                pts_us: frame.frame_ref.device_us,
            })
            .is_err()
        {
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
        let Some(dir) = entry["session"].as_str().map(str::to_string) else {
            return;
        };
        for side in ["before", "after"] {
            let Some(file) = entry[side]["file"].as_str().map(str::to_string) else {
                continue;
            };
            let path = self.root.join(&dir).join(&file);
            match std::fs::read(&path) {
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

fn write_image(dir: &Path, name: &str, frame: &phonedriver_core::frame::Frame) {
    let path = dir.join(name);
    let encoded = match encode_png(frame, 1.0) {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    if let Ok(mut f) = crate::private::options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
    {
        let _ = f.write_all(&encoded);
    }
}

fn write_job(root: &Path, dir_name: &str, manifest: &Value, files: &[WriteFile]) {
    let dir = root.join(dir_name);
    let _ = crate::private::dir(&dir);
    for file in files {
        write_image(&dir, &file.name, &file.frame);
    }
    let mut manifest = manifest.clone();
    for side in ["before", "after"] {
        if let Some(file) = manifest[side]["file"].as_str() {
            let path = dir.join(file);
            if let Ok(meta) = std::fs::metadata(&path) {
                manifest[side]["bytes"] = json!(meta.len());
            }
        }
    }
    if let Ok(mut file) = crate::private::options()
        .create(true)
        .append(true)
        .open(dir.join("manifest.jsonl"))
    {
        let _ = writeln!(file, "{manifest}");
    }
}

fn replace_after(
    root: &Path,
    dir_name: &str,
    n: u64,
    file: &str,
    frame: &phonedriver_core::frame::Frame,
    seq: u64,
    pts_us: Option<u64>,
) {
    let dir = root.join(dir_name);
    write_image(&dir, file, frame);
    let path = dir.join("manifest.jsonl");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let Ok(mut v) = serde_json::from_str::<Value>(line) else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        if v["n"].as_u64() == Some(n) {
            let mut meta = json!({"file": file, "seq": seq, "pts_us": pts_us});
            if let Ok(info) = std::fs::metadata(dir.join(file)) {
                meta["bytes"] = json!(info.len());
            }
            v["after"] = meta;
        }
        out.push_str(&v.to_string());
        out.push('\n');
    }
    if let Ok(mut f) = crate::private::options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
    {
        let _ = f.write_all(out.as_bytes());
    }
}

fn dir_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            total += dir_bytes(&entry.path());
        } else if let Ok(meta) = entry.metadata() {
            total += meta.len();
        }
    }
    total
}

fn prune(root: &Path, keep: &str, budget: u64) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut dirs: Vec<(String, u64, std::time::SystemTime)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|k| k.is_dir()))
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let time = e
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (name, dir_bytes(&e.path()), time)
        })
        .collect();
    let mut total: u64 = dirs.iter().map(|(_, n, _)| *n).sum();
    if total <= budget {
        return;
    }
    dirs.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    for (name, size, _) in dirs {
        if total <= budget {
            break;
        }
        if name == keep {
            continue;
        }
        if std::fs::remove_dir_all(root.join(&name)).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}
