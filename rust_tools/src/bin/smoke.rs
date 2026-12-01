use serde_json::{json, Map, Value};
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Instant;

const MIN_PYTHON: (u32, u32) = (3, 10);

fn python_command() -> String {
    env::var("PYTHON").unwrap_or_else(|_| {
        if cfg!(windows) {
            "python".to_string()
        } else {
            "python3".to_string()
        }
    })
}

fn project_root() -> PathBuf {
    if let Ok(root) = env::var("LEONIDA_SMOKE_ROOT") {
        if !root.is_empty() {
            return PathBuf::from(root);
        }
    }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("make_game.py").is_file() || cwd.join("scripts").join("smoke.py").is_file() {
        return cwd;
    }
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

fn find_command(command: &str) -> Option<PathBuf> {
    let direct = Path::new(command);
    if direct.components().count() > 1 {
        return direct.is_file().then(|| direct.to_path_buf());
    }
    let paths = env::var_os("PATH")?;
    for directory in env::split_paths(&paths) {
        let candidate = directory.join(command);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            for extension in ["exe", "cmd", "bat", "com"] {
                let candidate = directory.join(format!("{command}.{extension}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn command_text(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    match (stdout.is_empty(), stderr.is_empty()) {
        (false, false) => format!("{stdout}{stderr}"),
        (false, true) => stdout,
        (true, false) => stderr,
        (true, true) => String::new(),
    }
}

fn detect_command(command: &str, version_args: &[&str]) -> Value {
    let Some(exe) = find_command(command) else {
        return json!({"available": false, "path": null, "version": null});
    };
    let mut version = None;
    if !version_args.is_empty() {
        if let Ok(output) = Command::new(&exe).args(version_args).output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                let text = if stdout.trim().is_empty() {
                    stderr
                } else {
                    stdout
                };
                version = text
                    .lines()
                    .next()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_string);
            }
        }
    }
    json!({
        "available": true,
        "path": exe.to_string_lossy(),
        "version": version,
    })
}

fn detect_vulkan() -> Value {
    let sdk = env::var("VULKAN_SDK").ok().filter(|value| !value.is_empty());
    let glslang = find_command("glslangValidator").or_else(|| find_command("glslang"));
    let available = sdk.is_some() || glslang.is_some();
    let path = sdk
        .clone()
        .or_else(|| glslang.as_ref().map(|path| path.to_string_lossy().into_owned()));
    let version = sdk.or_else(|| glslang.map(|_| "glslang found".to_string()));
    json!({
        "available": available,
        "path": path,
        "version": version,
    })
}

fn python_version() -> (String, bool) {
    let output = Command::new(python_command())
        .args([
            "-c",
            "import sys; print('.'.join(map(str, sys.version_info[:3])))",
        ])
        .output();
    let Ok(output) = output else {
        return ("0.0.0".to_string(), false);
    };
    if !output.status.success() {
        return ("0.0.0".to_string(), false);
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let mut parts = version.split('.');
    let major = parts.next().and_then(|part| part.parse::<u32>().ok());
    let minor = parts.next().and_then(|part| part.parse::<u32>().ok());
    let satisfies = matches!((major, minor), (Some(major), Some(minor)) if (major, minor) >= MIN_PYTHON);
    (version, satisfies)
}

fn platform_string() -> String {
    let output = Command::new(python_command())
        .args(["-c", "import platform; print(platform.platform())"])
        .output();
    if let Ok(output) = output {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !text.is_empty() {
                return text;
            }
        }
    }
    format!("{}-{}", env::consts::OS, env::consts::ARCH)
}

struct Diagnostics {
    prerequisites: Vec<(String, Value)>,
    toolchains: Vec<(String, Value)>,
    all_ok: bool,
}

fn check_prerequisites(require_toolchains: &[String]) -> Diagnostics {
    let (version, satisfies) = python_version();
    let prerequisites = vec![(
        "python".to_string(),
        json!({
            "version": version,
            "satisfies": satisfies,
            "required": format!(">={}.{}", MIN_PYTHON.0, MIN_PYTHON.1),
        }),
    )];
    let toolchains = vec![
        ("cmake".to_string(), detect_command("cmake", &["--version"])),
        ("ninja".to_string(), detect_command("ninja", &["--version"])),
        ("compiler_msvc".to_string(), detect_command("cl", &[])),
        (
            "compiler_gcc".to_string(),
            detect_command("gcc", &["--version"]),
        ),
        (
            "compiler_clang".to_string(),
            detect_command("clang", &["--version"]),
        ),
        ("vulkan_sdk".to_string(), detect_vulkan()),
        ("node".to_string(), detect_command("node", &["--version"])),
        (
            "dotnet".to_string(),
            detect_command("dotnet", &["--version"]),
        ),
    ];
    let mut all_ok = satisfies;
    for requirement in require_toolchains {
        let found = if requirement == "compiler" {
            ["compiler_msvc", "compiler_gcc", "compiler_clang"]
                .iter()
                .any(|name| {
                    toolchains
                        .iter()
                        .find(|(key, _)| key == name)
                        .and_then(|(_, value)| value.get("available"))
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                })
        } else {
            toolchains
                .iter()
                .find(|(key, _)| key == requirement)
                .and_then(|(_, value)| value.get("available"))
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        if !found {
            all_ok = false;
        }
    }
    Diagnostics {
        prerequisites,
        toolchains,
        all_ok,
    }
}

fn diagnostics_json(diagnostics: &Diagnostics) -> Map<String, Value> {
    let mut prerequisites = Map::new();
    for (name, value) in &diagnostics.prerequisites {
        prerequisites.insert(name.clone(), value.clone());
    }
    let mut toolchains = Map::new();
    for (name, value) in &diagnostics.toolchains {
        toolchains.insert(name.clone(), value.clone());
    }
    let mut object = Map::new();
    object.insert(
        "prerequisites".to_string(),
        Value::Object(prerequisites),
    );
    object.insert("toolchains".to_string(), Value::Object(toolchains));
    object
}

fn run_output(program: impl AsRef<OsStr>, args: &[&OsStr], cwd: &Path) -> io::Result<Output> {
    Command::new(program).args(args).current_dir(cwd).output()
}

fn compile_quick(root: &Path) -> (bool, Option<String>, String) {
    let python = python_command();
    let targets = [
        root.join("make_game.py"),
        root.join("tools").join("rdna2spirv.py"),
        root.join("scripts").join("dev.py"),
        root.join("scripts").join("smoke.py"),
    ];
    for path in targets {
        if !path.is_file() {
            continue;
        }
        let output = Command::new(&python)
            .args(["-I", "-m", "compileall", "-q"])
            .arg(&path)
            .output();
        match output {
            Ok(output) => {
                if !output.status.success() {
                    let name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.to_string_lossy().into_owned());
                    return (
                        false,
                        Some(format!("{name} failed bytecode compilation")),
                        command_text(&output),
                    );
                }
            }
            Err(error) => return (false, Some(error.to_string()), String::new()),
        }
    }
    (true, None, String::new())
}

fn compile_full(root: &Path) -> (bool, Option<String>, String) {
    let output = Command::new(python_command())
        .args(["-I", "-m", "compileall", "-q"])
        .arg(root.join("tools"))
        .arg(root.join("scripts"))
        .arg(root.join("make_game.py"))
        .output();
    match output {
        Ok(output) => {
            if output.status.success() {
                (true, None, String::new())
            } else {
                (
                    false,
                    Some("One or more files failed bytecode compilation".to_string()),
                    command_text(&output),
                )
            }
        }
        Err(error) => (false, Some(error.to_string()), String::new()),
    }
}

fn check_python_compile(root: &Path, quick: bool) -> (bool, Option<String>, String) {
    if quick {
        compile_quick(root)
    } else {
        compile_full(root)
    }
}

fn rust_checker(root: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "check-no-game-data.exe"
    } else {
        "check-no-game-data"
    };
    if let Some(sibling) = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join(name)))
        .filter(|path| path.is_file())
    {
        return Some(sibling);
    }
    let built = root.join("rust_tools").join("target").join("release").join(name);
    built.is_file().then_some(built)
}

fn clean_room_check(root: &Path) -> Value {
    let start = Instant::now();
    let args = [root.join("make_game.py"), root.join("scripts").join("dev.py")];
    let explicit: Vec<&OsStr> = args.iter().map(|path| path.as_os_str()).collect();
    if let Some(checker) = rust_checker(root) {
        let output = run_output(&checker, &explicit, root);
        let duration_ms = start.elapsed().as_millis() as u64;
        return match output {
            Ok(output) => {
                let ok = output.status.success();
                let details = if ok {
                    "No game data or retail assets detected".to_string()
                } else {
                    let text = command_text(&output).trim().to_string();
                    if text.is_empty() {
                        format!("exit code {}", output.status.code().unwrap_or(-1))
                    } else {
                        text
                    }
                };
                json!({
                    "name": "clean_room_no_game_data",
                    "status": if ok { "PASS" } else { "FAIL" },
                    "duration_ms": duration_ms,
                    "details": details,
                })
            }
            Err(error) => json!({
                "name": "clean_room_no_game_data",
                "status": "FAIL",
                "duration_ms": duration_ms,
                "details": error.to_string(),
            }),
        };
    }
    let script = root.join("scripts").join("check_no_game_data.py");
    if !script.is_file() {
        return json!({
            "name": "clean_room_no_game_data",
            "status": "SKIP",
            "duration_ms": 0,
            "details": "scripts/check_no_game_data.py not present",
        });
    }
    let mut command_args = vec![OsStr::new("-I"), script.as_os_str()];
    command_args.push(args[0].as_os_str());
    command_args.push(OsStr::new("scripts/dev.py"));
    let output = run_output(python_command(), &command_args, root);
    let duration_ms = start.elapsed().as_millis() as u64;
    match output {
        Ok(output) => {
            let ok = output.status.success();
            let details = if ok {
                "No game data or retail assets detected".to_string()
            } else {
                String::from_utf8_lossy(&output.stderr).trim().to_string()
            };
            json!({
                "name": "clean_room_no_game_data",
                "status": if ok { "PASS" } else { "FAIL" },
                "duration_ms": duration_ms,
                "details": details,
            })
        }
        Err(error) => json!({
            "name": "clean_room_no_game_data",
            "status": "FAIL",
            "duration_ms": duration_ms,
            "details": error.to_string(),
        }),
    }
}

fn cli_help_check(label: &str, path: &Path, root: &Path) -> Value {
    if !path.is_file() {
        return json!({
            "name": format!("cli_help_{label}"),
            "status": "SKIP",
            "duration_ms": 0,
            "details": format!("{label} not found"),
        });
    }
    let start = Instant::now();
    let args = [
        OsStr::new("-I"),
        path.as_os_str(),
        OsStr::new("--help"),
    ];
    let output = run_output(python_command(), &args, root);
    let duration_ms = start.elapsed().as_millis() as u64;
    match output {
        Ok(output) => {
            let ok = output.status.success() && !output.stdout.is_empty();
            let details = if ok {
                format!("{label} --help exited with 0")
            } else {
                format!("Exit code {}", output.status.code().unwrap_or(-1))
            };
            json!({
                "name": format!("cli_help_{label}"),
                "status": if ok { "PASS" } else { "FAIL" },
                "duration_ms": duration_ms,
                "details": details,
            })
        }
        Err(error) => json!({
            "name": format!("cli_help_{label}"),
            "status": "FAIL",
            "duration_ms": duration_ms,
            "details": error.to_string(),
        }),
    }
}

fn unit_test_check(relative: &str, root: &Path) -> Option<Value> {
    let path = root.join(relative);
    if !path.is_file() {
        return None;
    }
    let start = Instant::now();
    let args = [OsStr::new("-I"), path.as_os_str()];
    let output = run_output(python_command(), &args, root);
    let duration_ms = start.elapsed().as_millis() as u64;
    let name = Path::new(relative)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| relative.to_string());
    Some(match output {
        Ok(output) => {
            let ok = output.status.success();
            let details = if ok {
                "Test suite passed".to_string()
            } else {
                String::from_utf8_lossy(&output.stderr).trim().to_string()
            };
            json!({
                "name": format!("test_{name}"),
                "status": if ok { "PASS" } else { "FAIL" },
                "duration_ms": duration_ms,
                "details": details,
            })
        }
        Err(error) => json!({
            "name": format!("test_{name}"),
            "status": "FAIL",
            "duration_ms": duration_ms,
            "details": error.to_string(),
        }),
    })
}

fn run_checks(root: &Path, quick: bool, _verbose: bool) -> Vec<Value> {
    let mut checks = Vec::new();
    let start = Instant::now();
    let (compile_ok, compile_err, compile_output) = check_python_compile(root, quick);
    if !compile_ok && !compile_output.trim().is_empty() {
        let _ = io::stderr().write_all(compile_output.as_bytes());
        if !compile_output.ends_with('\n') {
            eprintln!();
        }
    }
    checks.push(json!({
        "name": "python_compileall",
        "status": if compile_ok { "PASS" } else { "FAIL" },
        "duration_ms": start.elapsed().as_millis() as u64,
        "details": compile_err.unwrap_or_else(|| {
            if quick {
                "Core entry points compile cleanly".to_string()
            } else {
                "tools/, scripts/, make_game.py compile cleanly".to_string()
            }
        }),
    }));

    checks.push(clean_room_check(root));

    for (label, relative) in [
        ("make_game.py", "make_game.py"),
        ("tools/rdna2spirv.py", "tools/rdna2spirv.py"),
        ("scripts/dev.py", "scripts/dev.py"),
    ] {
        checks.push(cli_help_check(label, &root.join(relative), root));
    }

    if !quick {
        for relative in [
            "tests/test_dev_discovery.py",
            "tests/test_shader_ir_parse.py",
        ] {
            if let Some(check) = unit_test_check(relative, root) {
                checks.push(check);
            }
        }
    }
    checks
}

fn help() {
    println!("One-command synthetic source-only smoke suite (DX-07).");
    println!();
    println!("Usage: smoke [-h] [--quick] [--prereqs-only] [--json] [--require TOOL [TOOL ...]] [-v]");
    println!();
    println!("options:");
    println!("  -h, --help            show this help message and exit");
    println!("  --quick               Run fast sanity compilation and CLI help checks only (< 1s)");
    println!("  --prereqs-only        Discover toolchains and report prerequisite status without running checks");
    println!("  --json                Print machine-readable JSON summary");
    println!("  --require TOOL [TOOL ...]");
    println!("                        Require specific toolchain(s) to be present (e.g. cmake, ninja, compiler)");
    println!("  -v, --verbose         Print detailed execution output");
}

fn argument_error(message: &str) -> ! {
    eprintln!("smoke: error: {message}");
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut quick = false;
    let mut prereqs_only = false;
    let mut json_output = false;
    let mut verbose = false;
    let mut require = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                help();
                return;
            }
            "--quick" => quick = true,
            "--prereqs-only" => prereqs_only = true,
            "--json" => json_output = true,
            "-v" | "--verbose" => verbose = true,
            "--require" => {
                index += 1;
                let mut found = false;
                while index < args.len() && !args[index].starts_with('-') {
                    require.push(args[index].clone());
                    found = true;
                    index += 1;
                }
                if !found {
                    argument_error("argument --require: expected at least one argument");
                }
                continue;
            }
            other if other.starts_with("--require=") => {
                let value = &other["--require=".len()..];
                if value.is_empty() {
                    argument_error("argument --require: expected at least one argument");
                }
                require.push(value.to_string());
            }
            other => argument_error(&format!("unrecognized arguments: {other}")),
        }
        index += 1;
    }

    let root = project_root();
    let diagnostics = check_prerequisites(&require);
    let platform = platform_string();

    if !diagnostics.all_ok {
        if json_output {
            let mut report = Map::new();
            report.insert("schema_version".to_string(), json!(1));
            report.insert("platform".to_string(), json!(platform));
            report.insert("verdict".to_string(), json!("ERROR"));
            report.insert(
                "error".to_string(),
                json!("Required prerequisites or toolchains missing"),
            );
            for (name, value) in diagnostics_json(&diagnostics) {
                report.insert(name, value);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&Value::Object(report)).unwrap_or_default()
            );
        } else {
            eprintln!("error: required environment prerequisites or toolchains missing:");
            for (name, value) in &diagnostics.prerequisites {
                if !value
                    .get("satisfies")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    eprintln!(
                        "  - {}: {} (requires {})",
                        name,
                        value
                            .get("version")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown"),
                        value
                            .get("required")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown"),
                    );
                }
            }
            for requirement in &require {
                eprintln!("  - required toolchain '{requirement}' was not found");
            }
        }
        std::process::exit(2);
    }

    if prereqs_only {
        if json_output {
            let mut report = Map::new();
            report.insert("schema_version".to_string(), json!(1));
            report.insert("platform".to_string(), json!(platform));
            report.insert("verdict".to_string(), json!("PASS"));
            for (name, value) in diagnostics_json(&diagnostics) {
                report.insert(name, value);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&Value::Object(report)).unwrap_or_default()
            );
        } else {
            println!("Leonida Smoke Suite — Environment Discovery ({platform})");
            println!("Prerequisites:");
            for (name, value) in &diagnostics.prerequisites {
                let status = if value
                    .get("satisfies")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    "OK"
                } else {
                    "FAIL"
                };
                println!(
                    "  - {}: {} [{}]",
                    name,
                    value
                        .get("version")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown"),
                    status
                );
            }
            println!("Toolchains (optional for synthetic tests):");
            for (name, value) in &diagnostics.toolchains {
                let available = value
                    .get("available")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let status = if available { "PRESENT" } else { "NOT FOUND" };
                let detail = value
                    .get("version")
                    .and_then(Value::as_str)
                    .filter(|version| !version.is_empty())
                    .map(|version| format!(" ({version})"))
                    .unwrap_or_default();
                println!("  - {name}: {status}{detail}");
            }
        }
        return;
    }

    let checks = run_checks(&root, quick, verbose);
    let all_passed = checks.iter().all(|check| {
        check
            .get("status")
            .and_then(Value::as_str)
            .is_some_and(|status| status == "PASS" || status == "SKIP")
    });

    if json_output {
        let mut report = Map::new();
        report.insert("schema_version".to_string(), json!(1));
        report.insert("platform".to_string(), json!(platform));
        report.insert(
            "verdict".to_string(),
            json!(if all_passed { "PASS" } else { "FAIL" }),
        );
        for (name, value) in diagnostics_json(&diagnostics) {
            report.insert(name, value);
        }
        report.insert("checks".to_string(), Value::Array(checks));
        println!(
            "{}",
            serde_json::to_string_pretty(&Value::Object(report)).unwrap_or_default()
        );
    } else {
        println!("Leonida Smoke Suite — Source-Only Validation ({platform})");
        for check in &checks {
            let name = check.get("name").and_then(Value::as_str).unwrap_or("");
            let status = check
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("FAIL");
            let duration = check
                .get("duration_ms")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let details = check
                .get("details")
                .and_then(Value::as_str)
                .unwrap_or("");
            let status_tag = format!("[{status}]");
            println!("  {status_tag:<8} {name:<30} ({duration} ms) — {details}");
        }
        println!(
            "Verdict: {}",
            if all_passed {
                "PASS (All source-only checks succeeded)"
            } else {
                "FAIL"
            }
        );
    }

    if !all_passed {
        std::process::exit(1);
    }
    let _ = fs::metadata(&root);
}
