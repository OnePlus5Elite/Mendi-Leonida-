use std::env;
use std::fs;
use std::process;

const HELP: &str = "\
Judge a CI test run that has known failures, each fixed by an open pull request.

    ci-expected-failures FAILED_LIST EXIT_STATUS [EXPECTED ...]

FAILED_LIST is a UTF-8 file with one failed test name per line and an optional BOM.
EXIT_STATUS is the test runner's exit status. Each EXPECTED argument is one or more whitespace-separated
test names, so a workflow can pass one quoted list.

Exits 1 when an unexpected test failed, the runner failed without naming a test, or a signal terminated the runner.
Exits 2 on a usage error. `--help` prints this text. An expected failure absent from a completed run gets a GitHub
Actions notice so the list in the workflow can shrink.";

fn judge(failed: &[String], status: i64, expected: &[String]) -> (i32, Vec<String>) {
    let unexpected: Vec<&String> = failed
        .iter()
        .filter(|name| !expected.contains(name))
        .collect();
    let mut lines: Vec<String> = unexpected
        .iter()
        .map(|name| format!("::error::{name} failed"))
        .collect();
    if status < 0 || (128 < status && status <= 255) {
        lines.push(format!(
            "::error::abnormal test runner exit {status}; the failure list may be incomplete"
        ));
        return (1, lines);
    }
    if status != 0 && failed.is_empty() {
        lines.push(format!(
            "::error::the test runner exited with {status} without naming a failed test"
        ));
        return (1, lines);
    }
    for name in expected {
        if failed.contains(name) {
            lines.push(format!(
                "::warning::{name} failed, as expected until its fix is merged"
            ));
        } else {
            lines.push(format!(
                "::notice::{name} passed: drop it from the expected failures"
            ));
        }
    }
    (if unexpected.is_empty() { 0 } else { 1 }, lines)
}

fn read_failed(path: &str) -> Result<Vec<String>, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let bytes = bytes
        .strip_prefix(&[0xef, 0xbb, 0xbf])
        .unwrap_or(&bytes);
    let text = String::from_utf8(bytes.to_vec())
        .map_err(|error| format!("invalid utf-8: {error}"))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("-h")
        || args.first().map(String::as_str) == Some("--help")
    {
        println!("{HELP}");
        return;
    }
    if args.len() < 2 {
        eprintln!("{HELP}");
        process::exit(2);
    }
    let status = match args[1].trim().parse::<i64>() {
        Ok(status) => status,
        Err(_) => {
            eprintln!(
                "ci_expected_failures: EXIT_STATUS '{}' is not an integer",
                args[1]
            );
            process::exit(2);
        }
    };
    let failed = match read_failed(&args[0]) {
        Ok(failed) => failed,
        Err(error) => {
            eprintln!("ci_expected_failures: {}: {error}", args[0]);
            process::exit(2);
        }
    };
    let expected: Vec<String> = args[2..]
        .iter()
        .flat_map(|arg| arg.split_whitespace().map(str::to_string))
        .collect();
    let (code, lines) = judge(&failed, status, &expected);
    println!("{}", lines.join("\n"));
    process::exit(code);
}
