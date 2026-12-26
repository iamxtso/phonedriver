use std::path::PathBuf;
use std::process::Command;

use phonedriver_android::adb::Adb;
use serde_json::Value;

pub const PACKAGE: &str = "dev.phonedriver.testbed";

fn project_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testbeds/android")
}

fn android_home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("ANDROID_HOME") {
        return Some(home.into());
    }
    if let Some(root) = std::env::var_os("ANDROID_SDK_ROOT") {
        return Some(root.into());
    }
    let studio = if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Android/sdk"))
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Android").join("Sdk"))
    } else {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Android/Sdk"))
    };
    if studio.as_ref().is_some_and(|p| p.is_dir()) {
        return studio;
    }
    let brew = PathBuf::from("/opt/homebrew/share/android-commandlinetools");
    brew.is_dir().then_some(brew)
}

fn build() -> Vec<u8> {
    let mut gradlew = Command::new(project_dir().join("gradlew"));
    gradlew
        .arg("--console=plain")
        .arg("assembleDebug")
        .current_dir(project_dir());
    if let Some(home) = android_home() {
        gradlew.env("ANDROID_HOME", home);
    }
    let status = gradlew.status().expect("run gradlew");
    assert!(status.success(), "gradlew assembleDebug failed");
    std::fs::read(project_dir().join("app/build/outputs/apk/debug/app-debug.apk"))
        .expect("read apk")
}

/// Builds the testbed with Gradle, or takes the APK that `PHONEDRIVER_TESTBED_APK` names (the Mac mini has no JDK),
/// and installs it on `serial` through our adb client, so `ADB_SERVER_SOCKET` is honored (Gradle's own installer
/// ignores it).
pub async fn install(adb: &Adb, serial: &str) {
    let apk = match std::env::var("PHONEDRIVER_TESTBED_APK") {
        Ok(path) => std::fs::read(&path).expect("read PHONEDRIVER_TESTBED_APK"),
        Err(_) => build(),
    };
    adb.push(
        serial,
        &apk,
        "/data/local/tmp/phonedriver-testbed.apk",
        0o644,
    )
    .await
    .unwrap();
    // Android 17 starts an app that was in front when it was updated, without the extras it had: it did so 10 of 10,
    // and in 6 that start came after the next test's own and left the `taps` tab (API 37 emulator).
    adb.shell(serial, "am force-stop dev.phonedriver.testbed")
        .await
        .unwrap();
    let out = adb
        .shell(
            serial,
            "pm install -r /data/local/tmp/phonedriver-testbed.apk",
        )
        .await
        .unwrap();
    assert!(
        out.stdout_text().contains("Success"),
        "{}",
        out.stdout_text()
    );
    adb.shell(serial, "am force-stop dev.phonedriver.testbed")
        .await
        .unwrap();
}

pub async fn clear_log(adb: &Adb, serial: &str) {
    adb.shell(serial, "logcat -c").await.unwrap();
}

pub async fn read_log(adb: &Adb, serial: &str) -> Vec<Value> {
    let out = adb
        .shell(serial, "logcat -d -s PUTB:I -v raw")
        .await
        .unwrap();
    parse_log(&out.stdout_text())
}

pub fn parse_log(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .collect()
}

/// Brings the testbed to the front on the named tab (`taps`, `text`, `list`, `gestures`, `busy`, `secure`, `dialogs`, `web`).
pub async fn open_tab(adb: &Adb, serial: &str, tab: &str) {
    adb.shell(
        serial,
        &format!("am start -n {PACKAGE}/.MainActivity --es tab {tab}"),
    )
    .await
    .unwrap();
}

pub async fn wait_for_log(
    adb: &Adb,
    serial: &str,
    timeout_ms: u64,
    pred: impl Fn(&[Value]) -> bool,
) -> Vec<Value> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
    loop {
        let log = read_log(adb, serial).await;
        if pred(&log) || std::time::Instant::now() > deadline {
            return log;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

static INSTALLED: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();

pub async fn ensure_installed(adb: &Adb, serial: &str) {
    INSTALLED.get_or_init(|| install(adb, serial)).await;
}
