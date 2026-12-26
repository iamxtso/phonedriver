use super::*;

pub(super) fn stop_daemon() -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        eprintln!("error: cannot start the async runtime");
        return ExitCode::from(1);
    };
    let mut still_there = false;
    let runners = phonedriver_ios::runner::parents(&socket::roots());
    let mut daemon = None;
    match rt.block_on(Box::pin(crate::client::stop_daemon(&socket::socket_path()))) {
        Ok(Some(reply)) => {
            daemon = reply["pid"].as_u64().and_then(|p| u32::try_from(p).ok());
            println!("stopped the daemon (pid {})", reply["pid"]);
            let (removed, left) = crate::profile::ended(&reply);
            still_there = !left.is_empty();
            for line in removed.iter().chain(&left) {
                println!("{line}");
            }
        }
        Ok(None) => println!("no daemon is running"),
        Err(f) => {
            eprintln!("error: {}", f.message());
            return ExitCode::from(f.exit_code());
        }
    }
    let ended = phonedriver_ios::runner::end_orphans(&socket::roots());
    match phonedriver_ios::runner::left_behind(&ended, &runners, daemon) {
        0 => {}
        1 => println!("ended 1 iOS runner an earlier daemon had left running"),
        left => println!("ended {left} iOS runners an earlier daemon had left running"),
    }
    phonedriver_ios::simulator::keep_forks_in(phonedriver_core::home::sims_dir(&socket::roots()));
    rt.block_on(Box::pin(phonedriver_ios::device::put_back_xctest_logs(
        &socket::roots(),
    )));
    if still_there {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

pub(super) fn daemon_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
}

pub(super) fn run_stdio(env: &[String]) -> ExitCode {
    if let Err(why) = crate::farm::bridge::apply_env(env) {
        eprintln!("error: {why}");
        return ExitCode::from(2);
    }
    let Ok(rt) = daemon_runtime() else {
        eprintln!("error: cannot start the async runtime");
        return ExitCode::from(1);
    };
    match rt.block_on(Box::pin(crate::farm::bridge::run())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("error: {why}");
            ExitCode::from(1)
        }
    }
}

pub(super) fn run_daemon(trace: TraceOptions, pictures: bool) -> ExitCode {
    let Ok(rt) = daemon_runtime() else {
        eprintln!("error: cannot start the async runtime");
        return ExitCode::from(1);
    };
    let code = rt.block_on(Box::pin(async {
        let sources = Sources(vec![
            #[cfg(feature = "android")]
            ("android:", Arc::new(AdbSource::from_env(&socket::roots()))),
            ("sim:", Arc::new(SimSource::new(socket::roots()))),
            ("ios:", Arc::new(PhysicalSource::new(socket::roots()))),
        ]);
        let daemon = Daemon::start_with_pictures(
            Arc::new(sources),
            Config {
                home: socket::roots(),
            },
            trace,
            pictures,
        );
        daemon.notify_on_the_desktop();
        let listener = match socket::listen(&socket::socket_path()).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!(
                    "error: cannot listen on {}: {e}",
                    socket::socket_path().display()
                );
                return ExitCode::from(1);
            }
        };
        println!("ready {}", std::process::id());
        phonedriver_ios::device::put_back_xctest_logs(&socket::roots()).await;
        match daemon.serve_on(listener).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::from(1)
            }
        }
    }));
    // A source read past its limit leaves its match running on a blocking thread, which the runtime's drop would
    // wait for: the daemon would close its socket and live on, and the next call would start a second one (D909).
    rt.shutdown_background();
    code
}
