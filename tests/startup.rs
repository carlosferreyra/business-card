//! Checks which hosts each kind of invocation contacts, using a local proxy that records and drops
//! every connection. No request leaves the machine.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;

const UPDATE_HOST: &str = "api.github.com";
const RESUME_HOST: &str = "raw.githubusercontent.com";

fn run(args: &[&str]) -> (Output, Vec<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let proxy = format!("http://{}", listener.local_addr().unwrap());
    let (sender, requests) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut line = String::new();
            let _ = BufReader::new(stream.unwrap()).read_line(&mut line);
            if sender.send(line).is_err() {
                break;
            }
        }
    });

    let output = Command::new(env!("CARGO_BIN_EXE_carlosferreyra"))
        .args(args)
        .env("HTTPS_PROXY", &proxy)
        .env("https_proxy", &proxy)
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (output, requests.try_iter().collect())
}

fn contacted(requests: &[String], host: &str) -> bool {
    requests.iter().any(|request| request.contains(host))
}

#[test]
fn help_version_and_usage_errors_stay_offline() {
    for (args, code) in [
        (&["--help"][..], 0),
        (&["--version"][..], 0),
        (&["--bogus"][..], 2),
    ] {
        let (output, requests) = run(args);
        assert_eq!(output.status.code(), Some(code), "{args:?}");
        assert!(requests.is_empty(), "{args:?} contacted {requests:?}");
    }
}

#[test]
fn open_loads_links_without_checking_for_updates() {
    let (output, requests) = run(&["--open", "nonexistent"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(contacted(&requests, RESUME_HOST), "{requests:?}");
    assert!(!contacted(&requests, UPDATE_HOST), "{requests:?}");
}

#[test]
fn showing_the_card_checks_for_updates() {
    let (output, requests) = run(&[]);
    assert_eq!(output.status.code(), Some(0));
    assert!(contacted(&requests, UPDATE_HOST), "{requests:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("Carlos Ferreyra"));
}

#[test]
fn restarted_card_skips_the_update_check() {
    let (output, requests) = run(&["--__business-card-update-restarted"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(!contacted(&requests, UPDATE_HOST), "{requests:?}");
}
