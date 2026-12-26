//! Agent eval runner for `bench/agent-eval/run.sh` and `run-harness.sh`.
//!
//! `phonedriver-bench eval list|prompt|reset|check|cleanup ...` runs the tasks in
//! `bench/agent-eval/tasks.yaml`, and `phonedriver-bench stats <jsonl>` totals one transcript.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use phonedriver_android::adb::Adb;
use serde::Deserialize;
use serde_json::Value;

const EXPECT_WITHIN: Duration = Duration::from_secs(8);
const PACKAGE: &str = "dev.phonedriver.testbed";

#[derive(Deserialize, Clone)]
#[serde(rename_all = "snake_case")]
enum Step {
    Press(String),
    Shell(String),
    SleepMs(u64),
    Testbed(String),
    ClearLog,
    Script(String),
    Expect(Box<Expect>),
}

#[derive(Deserialize, Clone, Default)]
struct Expect {
    text: Option<String>,
    answer: Option<String>,
    log: Option<Value>,
    no_log: Option<Value>,
    shell: Option<ShellCheck>,
    script: Option<String>,
    timeout_ms: Option<u64>,
}

#[derive(Deserialize, Clone)]
struct ShellCheck {
    cmd: String,
    contains: String,
}

struct Ctx {
    bin: PathBuf,
    device: String,
    serial: String,
    adb: Adb,
    home: PathBuf,
    answer: String,
    files: JobFiles,
}

#[derive(Default)]
struct JobFiles {
    dir: PathBuf,
    answer: Option<String>,
    transcript: Option<String>,
}

impl Ctx {
    fn cli(&self, args: &[&str]) -> Result<String, String> {
        let out = Command::new(&self.bin)
            .env("PHONEDRIVER_HOME", &self.home)
            .env("PHONEDRIVER_SESSION", format!("scenario-{}", self.device))
            .arg("--device")
            .arg(&self.device)
            .args(args)
            .output()
            .map_err(|e| format!("cannot run {}: {e}", self.bin.display()))?;
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        if out.status.success() {
            Ok(stdout)
        } else {
            Err(format!(
                "phonedriver {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }

    fn script(&self, cmd: &str) -> Result<(), String> {
        let mut c = Command::new("sh");
        c.args(["-c", cmd])
            .current_dir(&self.files.dir)
            .env("SERIAL", &self.serial)
            .env("PHONEDRIVER_BIN", &self.bin)
            .env("PHONEDRIVER_DEVICE", &self.device);
        if let Some(a) = &self.files.answer {
            c.env("ANSWER_FILE", a);
        }
        if let Some(t) = &self.files.transcript {
            c.env("TRANSCRIPT_FILE", t);
        }
        let out = c.output().map_err(|e| format!("cannot run `{cmd}`: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        Err(format!(
            "`{cmd}` failed: {}{}",
            String::from_utf8_lossy(&out.stdout).trim(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }

    async fn shell(&self, cmd: &str) -> Result<String, String> {
        self.adb
            .shell(&self.serial, cmd)
            .await
            .map(|o| o.stdout_text())
            .map_err(|e| format!("adb shell {cmd}: {e}"))
    }

    async fn clear_log(&self) -> Result<(), String> {
        self.shell("logcat -c").await.map(drop)
    }

    fn layout(&self) -> Result<Value, String> {
        let out = self.cli(&["layout"])?;
        serde_json::from_str(&out).map_err(|e| format!("layout: {e}: {out}"))
    }

    async fn testbed(&self, tab: &str) -> Result<(), String> {
        self.shell(&format!(
            "am start -n {PACKAGE}/.MainActivity --es tab {tab}"
        ))
        .await?;
        let started = Instant::now();
        loop {
            if testbed_ready(&self.layout()?) {
                break;
            }
            if started.elapsed() > EXPECT_WITHIN {
                return Err(format!("the testbed's {tab} tab did not show"));
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        tokio::time::sleep(Duration::from_millis(1000)).await;
        self.clear_log().await
    }

    async fn log(&self) -> Vec<Value> {
        self.shell("logcat -d -s PUTB:I -v raw")
            .await
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
            .collect()
    }

    async fn run(&mut self, step: &Step) -> Result<(), String> {
        match step {
            Step::Press(key) => self.cli(&["press", key]).map(drop),
            Step::Shell(cmd) => self.shell(cmd).await.map(drop),
            Step::SleepMs(ms) => {
                tokio::time::sleep(Duration::from_millis(*ms)).await;
                Ok(())
            }
            Step::Testbed(tab) => self.testbed(tab).await,
            Step::ClearLog => self.clear_log().await,
            Step::Script(cmd) => self.script(cmd),
            Step::Expect(e) => self.expect(e).await,
        }
    }

    async fn expect(&self, e: &Expect) -> Result<(), String> {
        let started = Instant::now();
        let within = e.timeout_ms.map_or(EXPECT_WITHIN, Duration::from_millis);
        loop {
            match self.check(e).await {
                Ok(()) => return Ok(()),
                Err(why) if started.elapsed() > within => return Err(why),
                Err(_) => tokio::time::sleep(Duration::from_millis(500)).await,
            }
        }
    }

    async fn check(&self, e: &Expect) -> Result<(), String> {
        if let Some(t) = &e.text {
            let shown = self.cli(&["layout"])?;
            if !shown.contains(t.as_str()) {
                return Err(format!("{t:?} is not on screen:\n{shown}"));
            }
        }
        if let Some(a) = &e.answer
            && !self.answer.contains(a.as_str())
        {
            return Err(format!("the agent's answer has no {a:?}: {}", self.answer));
        }
        if let Some(cmd) = &e.script {
            self.script(cmd)?;
        }
        if let Some(check) = &e.shell {
            let out = self.shell(&check.cmd).await?;
            if !out.contains(&check.contains) {
                return Err(format!(
                    "`{}` printed no {:?}: {}",
                    check.cmd,
                    check.contains,
                    out.trim()
                ));
            }
        }
        if let Some(pattern) = &e.log {
            let log = self.log().await;
            if !log.iter().any(|ev| matches_pattern(ev, pattern)) {
                return Err(format!(
                    "the testbed log has no event like {pattern}: {log:?}"
                ));
            }
        }
        if let Some(pattern) = &e.no_log {
            let log = self.log().await;
            if log.iter().any(|ev| matches_pattern(ev, pattern)) {
                return Err(format!("the testbed log has an event like {pattern}"));
            }
        }
        Ok(())
    }
}

fn testbed_ready(windows: &Value) -> bool {
    windows.as_array().is_some_and(|ws| {
        ws.iter().any(|w| {
            w["package"] == PACKAGE
                && w["content"]
                    .as_array()
                    .is_some_and(|nodes| count_nodes(nodes) > 6)
        })
    })
}

fn count_nodes(nodes: &[Value]) -> usize {
    nodes
        .iter()
        .map(|n| {
            1 + n["children"]
                .as_array()
                .map_or(0, |children| count_nodes(children))
        })
        .sum()
}

fn stop_daemon(home: &Path) {
    let socket = home.join("run").join("daemon.sock");
    let Ok(out) = Command::new("lsof").arg("-t").arg(&socket).output() else {
        return;
    };
    for pid in String::from_utf8_lossy(&out.stdout).split_whitespace() {
        let _ = Command::new("kill").arg(pid).status();
    }
}

fn matches_pattern(event: &Value, pattern: &Value) -> bool {
    let (Some(e), Some(p)) = (event.as_object(), pattern.as_object()) else {
        return false;
    };
    p.iter().all(|(k, want)| match (e.get(k), want) {
        (Some(Value::Number(a)), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Some(got), want) => got == want,
        (None, _) => false,
    })
}

#[derive(Deserialize)]
struct Tasks {
    tasks: Vec<Task>,
}

#[derive(Deserialize)]
struct Task {
    name: String,
    set: String,
    prompt: String,
    #[serde(default, with = "serde_yaml::with::singleton_map_recursive")]
    reset: Vec<Step>,
    #[serde(default, with = "serde_yaml::with::singleton_map_recursive")]
    check: Vec<Step>,
    #[serde(default, with = "serde_yaml::with::singleton_map_recursive")]
    cleanup: Vec<Step>,
}

fn load_tasks(path: &Path) -> Result<Vec<Task>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_yaml::from_str::<Tasks>(&text)
        .map(|t| t.tasks)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// `phonedriver-bench eval list|prompt|reset|check|cleanup ...` for `bench/agent-eval/run.sh`.
/// `list <tasks.yaml> <set>` prints task names; `prompt <tasks.yaml> <name>` prints a prompt;
/// `reset|check|cleanup <tasks.yaml> <name> <phonedriver> <device> [answer-file]` runs that part of a task and exits 1 on failure.
pub async fn eval_main(args: &[String]) -> i32 {
    let [verb, file, rest @ ..] = args else {
        eprintln!("usage: eval list|prompt|reset|check|cleanup <tasks.yaml> ...");
        return 2;
    };
    let tasks = match load_tasks(Path::new(file)) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };
    match (verb.as_str(), rest) {
        ("list", [set]) => {
            tasks
                .iter()
                .filter(|t| &t.set == set)
                .for_each(|t| println!("{}", t.name));
            0
        }
        ("prompt", [name]) => match tasks.iter().find(|t| &t.name == name) {
            Some(t) => {
                println!("{}", t.prompt);
                0
            }
            None => 2,
        },
        (phase @ ("reset" | "check" | "cleanup"), [name, bin, device, tail @ ..]) => {
            let Some(task) = tasks.iter().find(|t| &t.name == name) else {
                eprintln!("no task {name}");
                return 2;
            };
            let serial = device
                .strip_prefix("android:")
                .unwrap_or(device)
                .to_string();
            let home =
                std::env::temp_dir().join(format!("phonedriver-eval-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&home);
            let mut ctx = Ctx {
                bin: PathBuf::from(bin),
                device: format!("android:{serial}"),
                adb: Adb::from_env(&phonedriver::daemon::socket::home()),
                serial,
                home,
                answer: tail
                    .first()
                    .and_then(|f| std::fs::read_to_string(f).ok())
                    .unwrap_or_default(),
                files: JobFiles {
                    dir: Path::new(file)
                        .parent()
                        .map(Path::to_path_buf)
                        .unwrap_or_default(),
                    answer: tail.first().cloned(),
                    transcript: tail.get(1).cloned(),
                },
            };
            let steps = match phase {
                "reset" => &task.reset,
                "check" => &task.check,
                _ => &task.cleanup,
            };
            let mut code = 0;
            for (i, step) in steps.iter().enumerate() {
                if let Err(e) = ctx.run(step).await {
                    println!("{phase} step {}: {e}", i + 1);
                    code = 1;
                    break;
                }
            }
            let _ = ctx.cli(&["release"]);
            stop_daemon(&ctx.home);
            code
        }
        _ => {
            eprintln!("bad eval arguments");
            2
        }
    }
}

/// Totals for one `claude -p --output-format stream-json` transcript.
pub fn transcript_stats(jsonl: &str) -> Value {
    let (mut calls, mut result) = (0u64, Value::Null);
    for line in jsonl.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match v["type"].as_str() {
            Some("assistant") => {
                calls += v["message"]["content"].as_array().map_or(0, |c| {
                    c.iter().filter(|b| b["type"] == "tool_use").count() as u64
                })
            }
            Some("result") => result = v,
            _ => {}
        }
    }
    let u = &result["usage"];
    let n = |k: &str| u[k].as_u64().unwrap_or(0);
    serde_json::json!({
        "tool_calls": calls,
        "turns": result["num_turns"],
        "input_tokens": n("input_tokens"),
        "output_tokens": n("output_tokens"),
        "cache_creation_tokens": n("cache_creation_input_tokens"),
        "cache_read_tokens": n("cache_read_input_tokens"),
        "total_tokens": n("input_tokens") + n("output_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens"),
        "cost_usd": result["total_cost_usd"],
        "duration_ms": result["duration_ms"],
        "is_error": result["is_error"],
        "answer": result["result"],
    })
}
