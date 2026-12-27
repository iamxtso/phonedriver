//! Single phonedriver root and runtime directory (decision D1444).

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP: &str = "phonedriver";
pub const LAYOUT: &str = "phonedriver-store-v1";

#[derive(Clone, Debug)]
pub struct Roots {
    pub root: PathBuf,
    pub runtime: PathBuf,
    pub source: &'static str,
    pub notes: Vec<String>,
}

pub trait Home {
    fn root(&self) -> PathBuf;
    fn roots(&self) -> Roots;
}

impl Home for Roots {
    fn root(&self) -> PathBuf {
        self.root.clone()
    }

    fn roots(&self) -> Roots {
        self.clone()
    }
}

impl Home for Path {
    fn root(&self) -> PathBuf {
        self.to_path_buf()
    }

    fn roots(&self) -> Roots {
        Roots::isolated(self)
    }
}

impl Home for PathBuf {
    fn root(&self) -> PathBuf {
        self.as_path().root()
    }

    fn roots(&self) -> Roots {
        Roots::isolated(self)
    }
}

fn env_os(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

fn absolute(value: &OsString) -> bool {
    Path::new(value).is_absolute()
}

fn home_dir() -> (PathBuf, Vec<String>) {
    if let Some(h) = env_os("HOME")
        && absolute(&h)
    {
        return (PathBuf::from(h), Vec::new());
    }
    if let Some(h) = env_os("USERPROFILE")
        && absolute(&h)
    {
        return (PathBuf::from(h), Vec::new());
    }
    let fallback = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    (
        fallback,
        vec!["HOME is unset, relative or not a directory; using the current directory".into()],
    )
}

fn unix_uid(base: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(meta) = std::fs::metadata(base) {
            return meta.uid();
        }
        if let Some(tmp) = env_os("TMPDIR")
            && let Ok(meta) = std::fs::metadata(Path::new(&tmp))
        {
            return meta.uid();
        }
        libc_geteuid()
    }
    #[cfg(not(unix))]
    {
        let _ = base;
        0
    }
}

#[cfg(unix)]
#[allow(unsafe_code)]
fn libc_geteuid() -> u32 {
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    unsafe { geteuid() }
}

fn runtime_for(home: &Path, notes: &mut Vec<String>) -> (PathBuf, &'static str) {
    if let Some(dir) = env_os("XDG_RUNTIME_DIR") {
        if absolute(&dir) {
            return (PathBuf::from(dir).join(APP), "XDG_RUNTIME_DIR");
        }
        notes.push(
            "XDG_RUNTIME_DIR is relative, ignored; using the per-user runtime fallback".into(),
        );
    }
    if cfg!(windows) {
        let fallback = env_os("TMPDIR")
            .or_else(|| env_os("TEMP"))
            .or_else(|| env_os("TMP"))
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(std::env::temp_dir);
        let path = fallback.join(format!("{APP}-{}", std::process::id()));
        if env_os("XDG_RUNTIME_DIR").is_none() {
            notes.push(format!(
                "XDG_RUNTIME_DIR is unset; using the per-user runtime fallback {}",
                path.display()
            ));
        }
        return (path, "fallback");
    }
    let uid = unix_uid(home);
    let path = match env_os("TMPDIR") {
        Some(tmp) if absolute(&tmp) => PathBuf::from(tmp).join(format!("{APP}-{uid}")),
        Some(_) => {
            notes.push(format!(
                "TMPDIR is not absolute, ignored; using /tmp/{APP}-{uid}"
            ));
            PathBuf::from("/tmp").join(format!("{APP}-{uid}"))
        }
        None => {
            notes.push(format!(
                "XDG_RUNTIME_DIR and TMPDIR are unset; using /tmp/{APP}-{uid}"
            ));
            PathBuf::from("/tmp").join(format!("{APP}-{uid}"))
        }
    };
    if env_os("XDG_RUNTIME_DIR").is_none() && !notes.iter().any(|n| n.contains("XDG_RUNTIME_DIR")) {
        notes.push(format!(
            "XDG_RUNTIME_DIR is unset; using the per-user runtime fallback {}",
            path.display()
        ));
    }
    (path, "fallback")
}

impl Roots {
    pub fn isolated(base: impl AsRef<Path>) -> Roots {
        let root = base.as_ref().to_path_buf();
        Roots {
            runtime: root.join("run"),
            root,
            source: "PHONEDRIVER_HOME",
            notes: Vec::new(),
        }
    }

    pub fn resolve() -> Roots {
        let (home, mut notes) = home_dir();
        let (root, source) = if let Some(value) = env_os("PHONEDRIVER_HOME") {
            if absolute(&value) {
                (PathBuf::from(value), "PHONEDRIVER_HOME")
            } else {
                notes.push("PHONEDRIVER_HOME is relative, ignored; using the default root".into());
                (home.join(format!(".{APP}")), "default")
            }
        } else {
            (home.join(format!(".{APP}")), "default")
        };
        let (runtime, _) = runtime_for(&home, &mut notes);
        Roots {
            root,
            runtime,
            source,
            notes,
        }
    }
}

pub fn config_file(home: &(impl Home + ?Sized)) -> PathBuf {
    home.root().join("config.toml")
}

pub fn daemon_log(home: &(impl Home + ?Sized)) -> PathBuf {
    home.root().join("daemon.log")
}

pub fn daemon_log_old(home: &(impl Home + ?Sized)) -> PathBuf {
    home.root().join("daemon.log.1")
}

pub fn store_db(home: &(impl Home + ?Sized)) -> PathBuf {
    home.root().join("store.db")
}

pub fn blobs_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    home.root().join("blobs").join("sha256")
}

pub fn blob_path(home: &(impl Home + ?Sized), sha256: &str) -> PathBuf {
    let first = sha256.get(0..2).unwrap_or("__");
    let second = sha256.get(2..4).unwrap_or("__");
    blobs_dir(home).join(first).join(second).join(sha256)
}

pub fn recordings_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    home.root().join("recordings")
}

pub fn cache(home: &(impl Home + ?Sized)) -> PathBuf {
    home.root().join("cache")
}

pub fn tmp_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    cache(home).join("tmp")
}

pub fn camera_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    cache(home).join("camera")
}

pub fn platform_tools_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    cache(home).join("platform-tools")
}

pub fn ddi_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    cache(home).join("ddi")
}

pub fn simio_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    cache(home).join("simio")
}

pub fn cmio_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    cache(home).join("cmio")
}

pub fn runner_cache_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    cache(home).join("runner")
}

pub fn runner_logs_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    runner_cache_dir(home).join("logs")
}

pub fn sims_dir(home: &(impl Home + ?Sized)) -> PathBuf {
    cache(home).join("sims")
}

pub fn run(home: &(impl Home + ?Sized)) -> PathBuf {
    home.roots().runtime
}

pub fn socket_path(home: &(impl Home + ?Sized)) -> PathBuf {
    run(home).join("daemon.sock")
}

pub fn lock_path(home: &(impl Home + ?Sized)) -> PathBuf {
    run(home).join("daemon.lock")
}

pub fn live_key_path(home: &(impl Home + ?Sized), port: u16) -> PathBuf {
    run(home).join(format!("live-{port}.key"))
}

pub fn device_key(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn create_dir_private(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(path)
    }
}

pub fn options_private() -> OpenOptions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut options = OpenOptions::new();
        options.mode(0o600);
        options
    }
    #[cfg(not(unix))]
    {
        OpenOptions::new()
    }
}

pub fn secure_file(path: &Path, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
        Ok(())
    }
}

pub fn secure_db_files(home: &(impl Home + ?Sized)) {
    let root = home.root();
    for name in ["store.db", "store.db-wal", "store.db-shm"] {
        let _ = secure_file(&root.join(name), 0o600);
    }
}

pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        create_dir_private(parent)?;
    }
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "refusing to write through a symlink",
        ));
    }
    let mut file = options_private()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    secure_file(path, 0o600)?;
    file.write_all(bytes)
}

pub fn sync_dir(path: &Path) {
    #[cfg(unix)]
    if let Ok(dir) = std::fs::File::open(path) {
        let _ = dir.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

pub fn write_atomic_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let parent = path.parent().unwrap_or(Path::new("."));
    create_dir_private(parent)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut file = options_private().write(true).create_new(true).open(&tmp)?;
    secure_file(&tmp, 0o600)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    sync_dir(parent);
    Ok(())
}

pub fn own_tree(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::symlink_metadata(path)?;
        if meta.file_type().is_dir() {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
            for entry in std::fs::read_dir(path)? {
                own_tree(&entry?.path())?;
            }
        } else if !meta.file_type().is_symlink() {
            let mode = if meta.permissions().mode() & 0o111 != 0 {
                0o700
            } else {
                0o600
            };
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

const ROOT_ENTRIES: &[&str] = &[
    "config.toml",
    "daemon.log",
    "daemon.log.1",
    "store.db",
    "store.db-wal",
    "store.db-shm",
    "store.db-journal",
    "blobs",
    "recordings",
    "cache",
];

pub fn foreign_entries(home: &(impl Home + ?Sized)) -> Vec<String> {
    let root = home.root();
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut found: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| !ROOT_ENTRIES.contains(&name.as_str()))
        .collect();
    found.sort();
    found
}

pub fn foreign_error(home: &(impl Home + ?Sized), found: &[String]) -> String {
    let root = home.root();
    format!(
        "the phonedriver root at {} holds entries this version does not use: {}. This version uses the single root with store.db, blobs, recordings, cache, config.toml, daemon.log, and does not migrate old data; move those entries aside or set another root with PHONEDRIVER_HOME. Run `phonedriver paths` to see the layout.",
        root.display(),
        found.join(", ")
    )
}

pub fn ensure_dirs(home: &(impl Home + ?Sized)) -> Result<(), String> {
    let roots = home.roots();
    for dir in [
        roots.root.clone(),
        blobs_dir(&roots),
        recordings_dir(&roots),
        cache(&roots),
        tmp_dir(&roots),
        platform_tools_dir(&roots),
        ddi_dir(&roots),
        simio_dir(&roots),
        cmio_dir(&roots),
        runner_cache_dir(&roots),
        roots.runtime.clone(),
    ] {
        create_dir_private(&dir).map_err(|e| {
            format!(
                "cannot create {}: {e}. Check the directory's permissions or set another root with PHONEDRIVER_HOME; run `phonedriver paths` to see every path.",
                dir.display()
            )
        })?;
    }
    Ok(())
}

pub fn ensure_home(home: &(impl Home + ?Sized)) -> Result<(), String> {
    let roots = home.roots();
    let found = foreign_entries(&roots);
    if !found.is_empty() {
        return Err(foreign_error(&roots, &found));
    }
    if let Ok(meta) = std::fs::symlink_metadata(&roots.root)
        && meta.file_type().is_symlink()
    {
        return Err(format!(
            "the phonedriver root at {} is a symlink; set another root with PHONEDRIVER_HOME or replace it with a real directory.",
            roots.root.display()
        ));
    }
    ensure_dirs(&roots)?;
    let config = config_file(&roots);
    match std::fs::symlink_metadata(&config) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => {
            return Err(format!(
                "{} is not a regular file; move it aside or set another root with PHONEDRIVER_HOME; run `phonedriver paths`.",
                config.display()
            ));
        }
        Ok(_) => {
            let _ = secure_file(&config, 0o600);
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            write_private(&config, b"").map_err(|e| {
                format!(
                    "cannot create {}: {e}. Check the directory's permissions or set another root with PHONEDRIVER_HOME; run `phonedriver paths`.",
                    config.display()
                )
            })?;
        }
        Err(e) => {
            return Err(format!("cannot inspect {}: {e}", config.display()));
        }
    }
    if let Ok(meta) = std::fs::symlink_metadata(daemon_log(&roots))
        && meta.is_file()
    {
        let _ = secure_file(&daemon_log(&roots), 0o600);
    }
    crate::store::ensure_db(&roots)?;
    Ok(())
}

pub fn permission_violations(home: &(impl Home + ?Sized)) -> Vec<String> {
    #[cfg(not(unix))]
    let _ = home;
    let mut out = Vec::new();
    #[cfg(unix)]
    {
        let roots = home.roots();
        use std::os::unix::fs::PermissionsExt;
        fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    continue;
                };
                let mode = meta.permissions().mode() & 0o777;
                if meta.file_type().is_dir() {
                    if mode != 0o700 {
                        out.push(format!("{} mode {:o}, expected 700", path.display(), mode));
                    }
                    walk(root, &path, out);
                } else if meta.file_type().is_symlink() {
                    continue;
                } else if meta.file_type().is_file() {
                    let is_tool = path.strip_prefix(root).ok().is_some_and(|p| {
                        p.starts_with("cache/platform-tools")
                            || p.starts_with("cache/simio")
                            || p.starts_with("cache/cmio")
                            || p.starts_with("cache/runner")
                    });
                    let expected = if is_tool && mode & 0o111 != 0 {
                        0o700
                    } else {
                        0o600
                    };
                    if mode != expected {
                        out.push(format!(
                            "{} mode {:o}, expected {:o}",
                            path.display(),
                            mode,
                            expected
                        ));
                    }
                }
            }
        }
        let mode = |p: &Path| {
            std::fs::symlink_metadata(p)
                .ok()
                .map(|m| m.permissions().mode() & 0o777)
        };
        if mode(&roots.root).is_some_and(|m| m != 0o700) {
            out.push(format!(
                "{} mode {:o}, expected 700",
                roots.root.display(),
                mode(&roots.root).unwrap_or(0)
            ));
        }
        if let Some(m) = mode(&roots.runtime)
            && m != 0o700
        {
            out.push(format!(
                "{} mode {:o}, expected 700",
                roots.runtime.display(),
                m
            ));
        }
        if let Ok(entries) = std::fs::read_dir(&roots.root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&roots.root, &path, &mut out);
                } else if path.is_file() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let expected = if name == "daemon.log"
                        || name == "daemon.log.1"
                        || name == "config.toml"
                        || name.starts_with("store.db")
                    {
                        0o600
                    } else {
                        continue;
                    };
                    if let Some(m) = mode(&path)
                        && m != expected
                    {
                        out.push(format!(
                            "{} mode {:o}, expected {:o}",
                            path.display(),
                            m,
                            expected
                        ));
                    }
                }
            }
        }
    }
    out.sort();
    out
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
