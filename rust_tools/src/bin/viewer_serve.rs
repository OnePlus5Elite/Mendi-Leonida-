use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::Arc;
use std::thread;

const LOOPBACK_HOSTS: &[&str] = &["127.0.0.1", "localhost", "[::1]"];
const VIEWER_PAGES: &[&str] = &["/", "/index.html"];

fn error_text(error: &io::Error) -> String {
    let text = error.to_string();
    if let Some(index) = text.rfind(" (os error ") {
        return text[..index].to_string();
    }
    text
}

fn usage() -> &'static str {
    "Usage: viewer-serve [--world DIR] [--port 8765]"
}

fn parse_port(text: &str) -> Result<u16, String> {
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("invalid int value: '{text}'"));
    }
    match text.parse::<u16>() {
        Ok(value) => Ok(value),
        Err(_) => Err("must be 0-65535".to_string()),
    }
}

fn host_allowed(host: Option<&str>) -> bool {
    let Some(host) = host else {
        return true;
    };
    let host = host.trim().to_lowercase();
    if host.is_empty() {
        return false;
    }
    let (name, port) = if let Some(rest) = host.strip_prefix('[') {
        let Some(end) = rest.find(']') else {
            return false;
        };
        let name = format!("[{}]", &rest[..end]);
        let suffix = &rest[end + 1..];
        if suffix.is_empty() {
            (name, None)
        } else if let Some(port) = suffix.strip_prefix(':') {
            (name, Some(port))
        } else {
            return false;
        }
    } else {
        let mut parts = host.splitn(2, ':');
        let mut name = parts.next().unwrap_or("").to_string();
        let port = parts.next();
        if let Some(port) = port {
            if port.contains(':') {
                return false;
            }
        }
        if name.ends_with('.') {
            name.pop();
        }
        (name, port)
    };
    if let Some(port) = port {
        if port.is_empty()
            || port.len() > 5
            || !port.chars().all(|c| c.is_ascii_digit())
            || port.parse::<u32>().map_or(true, |value| value > 65535)
        {
            return false;
        }
    }
    LOOPBACK_HOSTS.contains(&name.as_str())
}

fn is_reserved_segment(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_uppercase();
    matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "CONIN$"
            | "CONOUT$"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "COM¹"
            | "COM²"
            | "COM³"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
            | "LPT¹"
            | "LPT²"
            | "LPT³"
    )
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hi = (bytes[index + 1] as char).to_digit(16);
            let lo = (bytes[index + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn realpath_lenient(path: &Path) -> Option<PathBuf> {
    let mut missing = Vec::<OsString>::new();
    let mut current = path.to_path_buf();
    loop {
        match fs::canonicalize(&current) {
            Ok(mut resolved) => {
                for component in missing.iter().rev() {
                    resolved.push(component);
                }
                return Some(resolved);
            }
            Err(_) => {
                missing.push(current.file_name()?.to_os_string());
                current = current.parent()?.to_path_buf();
            }
        }
    }
}

fn safe_world_path(world: &Path, request_path: &str) -> Option<PathBuf> {
    let clean = request_path.split('#').next()?.split('?').next()?;
    if !clean.starts_with("/world/") {
        return None;
    }
    let relative = percent_decode(&clean["/world/".len()..]);
    if relative.is_empty() || relative.contains('\0') {
        return None;
    }
    if relative.starts_with('/') || relative.starts_with('\\') || relative.ends_with('/') || relative.ends_with('\\') {
        return None;
    }
    let normalized = relative.replace('\\', "/");
    let parts: Vec<&str> = normalized.split('/').collect();
    for part in &parts {
        if part.is_empty() || *part == "." || *part == ".." || part.contains(':') || is_reserved_segment(part) {
            return None;
        }
    }
    if Path::new(&relative).is_absolute() || Path::new(&normalized).is_absolute() {
        return None;
    }
    let real_world = fs::canonicalize(world).ok()?;
    let target = parts.iter().fold(real_world.clone(), |path, part| path.join(part));
    let real_target = realpath_lenient(&target)?;
    if real_target == real_world || !real_target.starts_with(&real_world) {
        return None;
    }
    if real_target.is_dir() {
        return None;
    }
    Some(real_target)
}

fn find_viewer_dir() -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        let mut current = exe.parent().map(Path::to_path_buf);
        for _ in 0..8 {
            let Some(path) = current else {
                break;
            };
            if path.join("viewer").join("index.html").is_file() {
                return path.join("viewer");
            }
            current = path.parent().map(Path::to_path_buf);
        }
    }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    cwd.join("viewer")
}

fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "glb" => "model/gltf-binary",
        "gltf" => "model/gltf+json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        "bin" => "application/octet-stream",
        _ => "application/octet-stream",
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Error",
    }
}

fn send_all(stream: &mut TcpStream, data: &[u8]) {
    let _ = stream.write_all(data);
}

fn send_error(stream: &mut TcpStream, status: u16, message: &str, head_only: bool) {
    let body = format!("{status} {}\n{message}\n", reason(status));
    let header = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        reason(status),
        body.len()
    );
    send_all(stream, header.as_bytes());
    if !head_only {
        send_all(stream, body.as_bytes());
    }
}

fn send_file(stream: &mut TcpStream, path: &Path, head_only: bool) {
    let body = match fs::read(path) {
        Ok(body) => body,
        Err(_) => {
            send_error(stream, 404, "File not found", head_only);
            return;
        }
    };
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        mime_for(path),
        body.len()
    );
    send_all(stream, header.as_bytes());
    if !head_only {
        send_all(stream, &body);
    }
}

fn clean_request_path(path: &str) -> String {
    let mut clean = path.split('#').next().unwrap_or("").split('?').next().unwrap_or("").to_string();
    if !clean.starts_with("/world/") {
        while clean.starts_with("//") {
            clean.remove(0);
        }
    }
    clean
}

fn handle(mut stream: TcpStream, world: Option<Arc<PathBuf>>, viewer: Arc<PathBuf>) {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buffer.extend_from_slice(&chunk[..n]);
                if buffer.windows(4).any(|window| window == b"\r\n\r\n") || buffer.windows(4).any(|window| window == b"\n\n") {
                    break;
                }
                if buffer.len() > 64 * 1024 {
                    send_error(&mut stream, 400, "Request too large", false);
                    return;
                }
            }
            Err(_) => return,
        }
    }
    let text = String::from_utf8_lossy(&buffer);
    let mut lines = text.split('\n');
    let request_line = lines.next().unwrap_or("").trim_end_matches('\r');
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    if method.is_empty() || target.is_empty() || !target.starts_with('/') || (method != "GET" && method != "HEAD") {
        send_error(&mut stream, 400, "Bad request", method == "HEAD");
        return;
    }
    let head_only = method == "HEAD";
    let mut hosts = Vec::new();
    for line in lines {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("host") {
                hosts.push(value.trim().to_string());
            }
        }
    }
    if hosts.len() > 1 {
        send_error(&mut stream, 400, "Duplicate Host header", head_only);
        return;
    }
    if !host_allowed(hosts.first().map(String::as_str)) {
        send_error(
            &mut stream,
            403,
            "Forbidden: open the viewer at http://127.0.0.1 or http://localhost",
            head_only,
        );
        return;
    }
    let clean = clean_request_path(target);
    if clean.starts_with("/world/") {
        let Some(world) = world.as_deref() else {
            send_error(&mut stream, 404, "File not found", head_only);
            return;
        };
        match safe_world_path(world, target) {
            Some(path) => send_file(&mut stream, &path, head_only),
            None => send_error(&mut stream, 403, "Forbidden", head_only),
        }
        return;
    }
    if !VIEWER_PAGES.contains(&clean.as_str()) {
        send_error(&mut stream, 404, "File not found", head_only);
        return;
    }
    send_file(&mut stream, &viewer.join("index.html"), head_only);
}

fn main() {
    let mut world: Option<PathBuf> = None;
    let mut port: u16 = 8765;
    let args: Vec<String> = env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("{}", usage());
                return;
            }
            "--world" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    eprintln!("viewer-serve: error: --world expects a directory");
                    process::exit(2);
                };
                world = Some(PathBuf::from(value));
            }
            "--port" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    eprintln!("viewer-serve: error: --port expects a number");
                    process::exit(2);
                };
                match parse_port(value) {
                    Ok(value) => port = value,
                    Err(error) => {
                        eprintln!("viewer-serve: error: argument --port: {error}");
                        process::exit(2);
                    }
                }
            }
            other if other.starts_with("--world=") => {
                world = Some(PathBuf::from(&other["--world=".len()..]));
            }
            other if other.starts_with("--port=") => {
                match parse_port(&other["--port=".len()..]) {
                    Ok(value) => port = value,
                    Err(error) => {
                        eprintln!("viewer-serve: error: argument --port: {error}");
                        process::exit(2);
                    }
                }
            }
            other => {
                eprintln!("viewer-serve: error: unrecognized argument: {other}");
                eprintln!("{}", usage());
                process::exit(2);
            }
        }
        index += 1;
    }
    if let Some(path) = &world {
        if !path.is_dir() {
            eprintln!("viewer-serve: error: --world is not a directory: {}", path.display());
            process::exit(2);
        }
    }
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!(
                "viewer-serve: error: can't listen on port {port}: {}. Is a viewer already running? --port 0 asks the OS for a free port",
                error_text(&error)
            );
            process::exit(2);
        }
    };
    let bound = listener.local_addr().map(|address| address.port()).unwrap_or(port);
    let world = world.map(Arc::new);
    let viewer = Arc::new(find_viewer_dir());
    let _ = ctrlc::set_handler(|| {
        println!("viewer: stopped");
        let _ = io::stdout().flush();
        process::exit(0);
    });
    println!(
        "viewer: http://127.0.0.1:{bound}/  world: {}",
        world
            .as_deref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(none: test terrain)".to_string())
    );
    let _ = io::stdout().flush();
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        let world = world.clone();
        let viewer = viewer.clone();
        thread::spawn(move || handle(stream, world, viewer));
    }
}
