use std::collections::VecDeque;
use std::env;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

fn python_command() -> String {
    env::var("PYTHON").unwrap_or_else(|_| {
        if cfg!(windows) {
            "python".to_string()
        } else {
            "python3".to_string()
        }
    })
}

fn run_file(path: &str) -> (i32, String) {
    let mut child = match Command::new(python_command())
        .arg("-I")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return (1, format!("Could not start test: {error}\n")),
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out_thread = thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(mut stdout) = stdout {
            let _ = stdout.read_to_end(&mut data);
        }
        data
    });
    let err_thread = thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(mut stderr) = stderr {
            let _ = stderr.read_to_end(&mut data);
        }
        data
    });
    let status = child.wait();
    let mut output = out_thread.join().unwrap_or_default();
    output.extend_from_slice(&err_thread.join().unwrap_or_default());
    let code = status.map(|status| status.code().unwrap_or(1)).unwrap_or(1);
    (code, String::from_utf8_lossy(&output).into_owned())
}

fn parse_jobs(value: &str) -> Result<usize, String> {
    if value.is_empty() || !value.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("invalid int value: '{value}'"));
    }
    match value.parse::<usize>() {
        Ok(jobs) if jobs >= 1 => Ok(jobs),
        _ => Err("jobs must be positive".to_string()),
    }
}

fn main() {
    let mut jobs = 1usize;
    let args: Vec<String> = env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("Run selected standalone Python test files, one subprocess per file.");
                println!("Usage: run-standalone-tests [-j N]");
                return;
            }
            "-j" | "--jobs" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    eprintln!("run-standalone-tests: error: -j/--jobs expects a number");
                    std::process::exit(2);
                };
                match parse_jobs(value) {
                    Ok(value) => jobs = value,
                    Err(error) => {
                        eprintln!("run-standalone-tests: error: argument -j/--jobs: {error}");
                        std::process::exit(2);
                    }
                }
            }
            other if other.starts_with("--jobs=") => {
                match parse_jobs(&other["--jobs=".len()..]) {
                    Ok(value) => jobs = value,
                    Err(error) => {
                        eprintln!("run-standalone-tests: error: argument --jobs: {error}");
                        std::process::exit(2);
                    }
                }
            }
            other if other.starts_with("-j") && other.len() > 2 => {
                match parse_jobs(&other[2..]) {
                    Ok(value) => jobs = value,
                    Err(error) => {
                        eprintln!("run-standalone-tests: error: argument -j: {error}");
                        std::process::exit(2);
                    }
                }
            }
            other => {
                eprintln!("run-standalone-tests: error: unrecognized argument: {other}");
                std::process::exit(2);
            }
        }
        index += 1;
    }
    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        eprintln!("run-standalone-tests: cannot read the selected paths");
        std::process::exit(2);
    }
    let paths: Vec<String> = input
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    if paths.is_empty() {
        eprintln!("No standalone test files selected");
        std::process::exit(1);
    }
    let queue = Arc::new(Mutex::new(VecDeque::from(paths.clone())));
    let (sender, receiver) = mpsc::sync_channel::<(String, i32, String)>(0);
    let mut failed = Vec::new();
    thread::scope(|scope| {
        for _ in 0..jobs.min(paths.len()) {
            let queue = Arc::clone(&queue);
            let sender = sender.clone();
            scope.spawn(move || loop {
                let path = match queue.lock() {
                    Ok(mut queue) => queue.pop_front(),
                    Err(_) => None,
                };
                let Some(path) = path else {
                    break;
                };
                let (code, output) = run_file(&path);
                if sender.send((path, code, output)).is_err() {
                    break;
                }
            });
        }
        drop(sender);
        for (path, code, output) in receiver {
            println!("== {path}");
            print!("{output}");
            if !output.is_empty() && !output.ends_with('\n') {
                println!();
            }
            let _ = io::stdout().flush();
            if code != 0 {
                failed.push(path);
            }
        }
    });
    failed.sort();
    for path in &failed {
        println!("::error file={path}::{path} failed");
    }
    println!("{} files, {} files failed", paths.len(), failed.len());
    if !failed.is_empty() {
        std::process::exit(1);
    }
}
