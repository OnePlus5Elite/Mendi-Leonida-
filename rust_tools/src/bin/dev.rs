use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

const BOOT_TRACE: &str = "tools/boot_trace.py";
const GUEST_SCENE: &str = "scripts/run_guest_scene.py";
const SMOKE: &str = "scripts/smoke.py";

const TOOLS: &[(&str, &str, &[&str])] = &[
    (
        "boot-trace",
        BOOT_TRACE,
        &[
            "Python 3",
            "Startup JSONL from gta6rt --trace or stderr from gta6rt --trace-d3d12",
        ],
    ),
    (
        "guest-scene",
        GUEST_SCENE,
        &[
            "Python 3",
            "gta6rt and tiny_guest_draw built with LEONIDA_GUEST_SCENE (static SDL3)",
            "Vulkan and the synthetic M1.5 shader fixture with a spirv/ directory",
            "Wine when running the Windows loader outside Windows",
        ],
    ),
    (
        "smoke",
        SMOKE,
        &[
            "Python 3.10+",
            "Synthetic source-only smoke suite (compilation, clean-room, CLI help, fast tests)",
        ],
    ),
];

fn python_command() -> String {
    let fallback = env::var("PYTHON").unwrap_or_else(|_| {
        if cfg!(windows) {
            "python".to_string()
        } else {
            "python3".to_string()
        }
    });
    let output = Command::new(&fallback)
        .args(["-c", "import sys; print(sys.executable)"])
        .output();
    match output {
        Ok(output) if output.status.success() => {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if path.is_empty() {
                fallback
            } else {
                path
            }
        }
        _ => fallback,
    }
}

fn project_root() -> PathBuf {
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut current = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| cwd.clone());
    for _ in 0..8 {
        if current.join("make_game.py").is_file() || current.join(".git").exists() {
            return current;
        }
        let Some(parent) = current.parent() else {
            break;
        };
        current = parent.to_path_buf();
    }
    cwd
}

fn discover(root: &Path) -> Value {
    let tools: Vec<Value> = TOOLS
        .iter()
        .map(|(name, path, requirements)| {
            let present = root.join(path).is_file();
            json!({
                "id": name,
                "path": path,
                "present": present,
                "help_argv": if present {
                    json!([python_command(), "-I", path, "--help"])
                } else {
                    Value::Null
                },
                "requirements": requirements,
            })
        })
        .collect();
    json!({
        "schema_version": 1,
        "tools": tools,
        "live_controls": {
            "available": false,
            "reason": "This entry point does not expose live attach, pause, step, input or screenshots.",
        },
    })
}

fn shell_quote(text: &str) -> String {
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c))
    {
        return text.to_string();
    }
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn format_help_command(argv: &[String]) -> String {
    if cfg!(windows) {
        let quoted = argv
            .iter()
            .map(|arg| format!("'{}'", arg.replace('\'', "''")))
            .collect::<Vec<_>>()
            .join(" ");
        format!("& {quoted}")
    } else {
        argv.iter().map(|arg| shell_quote(arg)).collect::<Vec<_>>().join(" ")
    }
}

fn run_producer(root: &Path, relative_path: &str, args: &[String]) -> i32 {
    let producer = root.join(relative_path);
    if !producer.is_file() {
        eprintln!("error: {relative_path} is missing; use a complete Leonida checkout");
        return 2;
    }
    let mut command = Command::new(python_command());
    command.arg("-I").arg(&producer).args(args);
    match command.status() {
        Ok(status) => status.code().unwrap_or(2),
        Err(error) => {
            eprintln!("error: could not run {relative_path}: {error}");
            2
        }
    }
}

fn guest_scene(root: &Path, args: &[String]) -> i32 {
    let help = args.iter().any(|arg| arg == "-h" || arg == "--help");
    let mut out = None;
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--out" {
            index += 1;
            out = args.get(index).cloned();
        } else if let Some(value) = args[index].strip_prefix("--out=") {
            out = Some(value.to_string());
        }
        index += 1;
    }
    if !help && out.as_deref().map(str::trim).unwrap_or("").is_empty() {
        eprintln!("usage: dev.py guest-scene [-h] [--out PATH]");
        eprintln!("dev.py guest-scene: error: --out PATH is required to keep the scene results");
        return 2;
    }
    run_producer(root, GUEST_SCENE, args)
}

fn help() {
    println!("Use development tools from this Leonida checkout.");
    println!("Usage: dev.py {{discover,boot-trace,guest-scene,smoke}} ...");
    println!("  discover [--json]                 list producer scripts and their requirements");
    println!("  boot-trace ...                    summarize startup and D3D12 boot traces");
    println!("  guest-scene --out PATH ...        run the synthetic guest scene with a required --out");
    println!("  smoke ...                         run the synthetic source-only smoke suite (DX-07)");
}

fn main() {
    let root = project_root();
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        help();
        process::exit(2);
    }
    if args[0] == "-h" || args[0] == "--help" {
        help();
        return;
    }
    if args[0] == "boot-trace" {
        process::exit(run_producer(&root, BOOT_TRACE, &args[1..]));
    }
    if args[0] == "guest-scene" {
        process::exit(guest_scene(&root, &args[1..]));
    }
    if args[0] == "smoke" {
        process::exit(run_producer(&root, SMOKE, &args[1..]));
    }
    if args[0] != "discover" {
        eprintln!("dev.py: error: unknown command: {}", args[0]);
        help();
        process::exit(2);
    }
    let mut json_output = false;
    for arg in &args[1..] {
        match arg.as_str() {
            "--json" => json_output = true,
            "-h" | "--help" => {
                help();
                return;
            }
            other => {
                eprintln!("dev.py: error: unrecognized arguments: {other}");
                process::exit(2);
            }
        }
    }
    let result = discover(&root);
    if json_output {
        println!("{}", serde_json::to_string_pretty(&result).unwrap_or_default());
        return;
    }
    println!("Paths and help commands are relative to the Leonida checkout root.");
    if let Some(tools) = result.get("tools").and_then(Value::as_array) {
        for tool in tools {
            let id = tool.get("id").and_then(Value::as_str).unwrap_or("");
            let path = tool.get("path").and_then(Value::as_str).unwrap_or("");
            let present = tool.get("present").and_then(Value::as_bool).unwrap_or(false);
            println!("{id}: {path} ({})", if present { "present" } else { "missing" });
            if let Some(argv) = tool.get("help_argv").and_then(Value::as_array) {
                let argv: Vec<String> = argv
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                if !argv.is_empty() {
                    println!("  Help: {}", format_help_command(&argv));
                }
            }
            println!("  Requirements (not checked):");
            if let Some(requirements) = tool.get("requirements").and_then(Value::as_array) {
                for requirement in requirements.iter().filter_map(Value::as_str) {
                    println!("    - {requirement}");
                }
            }
        }
    }
    println!(
        "Live controls: unavailable. {}",
        result
            .get("live_controls")
            .and_then(|value| value.get("reason"))
            .and_then(Value::as_str)
            .unwrap_or("")
    );
    let _ = fs::metadata(&root);
}
