//! Benchmark evaluator commands used by `bench/agent-eval`.

mod eval;

#[tokio::main]
async fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.first().map(String::as_str) == Some("eval") {
        std::process::exit(eval::eval_main(&raw[1..]).await);
    }
    if let (Some("stats"), Some(file)) = (raw.first().map(String::as_str), raw.get(1)) {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        println!("{}", eval::transcript_stats(&text));
        return;
    }
    eprintln!("usage: phonedriver-bench eval|stats ...");
    std::process::exit(2);
}
