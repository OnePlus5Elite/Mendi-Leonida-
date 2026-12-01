use std::env;
use std::path::Path;
use std::process::{self, Command};

const HELP: &str = "\
Check that a downloaded apt signing key is the one CI pins, before apt is told to trust it.

    check-apt-key KEYFILE FINGERPRINT

The CI workflows fetch the WineHQ and apt.llvm.org signing keys over HTTPS and hand them to apt. Every other download
in CI is pinned (actions by commit, glslang by SHA-256, the Vulkan headers by commit); this pins the keys by the
fingerprint each project publishes. The key file must hold exactly one primary key, and its fingerprint must be
FINGERPRINT (40 hex digits; spaces and case don't matter). A second primary key appended to the file fails the check
too, since apt would trust it as well. Subkeys are allowed: they are bound to the primary key.

Reads the key with `gpg --show-keys --with-colons` (GnuPG 2.2.8+), which lists a key file without importing it, so no
keyring changes. Exits 0 when the key matches, 1 when it doesn't or gpg can't read it, 2 on a usage error.";

fn py_repr(text: &str) -> String {
    let mut out = String::from("'");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('\'');
    out
}

fn normalize(fingerprint: &str) -> Option<String> {
    let digits: String = fingerprint
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    if digits.len() == 40 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(digits)
    } else {
        None
    }
}

fn primary_fingerprints(colons: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut expect_primary_fpr = false;
    for line in colons.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        let tag = fields.first().copied().unwrap_or("");
        match tag {
            "pub" => {
                if expect_primary_fpr {
                    out.push(String::new());
                }
                expect_primary_fpr = true;
            }
            "fpr" if expect_primary_fpr => {
                out.push(fields.get(9).map_or(String::new(), |fp| fp.trim().to_uppercase()));
                expect_primary_fpr = false;
            }
            "sub" | "ssb" | "sec" => {
                if expect_primary_fpr {
                    out.push(String::new());
                }
                expect_primary_fpr = false;
            }
            _ => {}
        }
    }
    if expect_primary_fpr {
        out.push(String::new());
    }
    out
}

fn show_keys(path: &str, gpg: &[String]) -> Result<String, String> {
    let mut command = Command::new(&gpg[0]);
    command
        .args(&gpg[1..])
        .args(["--batch", "--show-keys", "--with-colons", "--"])
        .arg(path);
    let result = command.output().map_err(|error| error.to_string())?;
    let stderr = String::from_utf8_lossy(&result.stderr);
    if !result.status.success() {
        let code = result.status.code().map_or_else(
            || "signal".to_string(),
            |code| code.to_string(),
        );
        let reason = if stderr.trim().is_empty() {
            format!("exit {code}")
        } else {
            stderr.trim().to_string()
        };
        return Err(format!("gpg could not read {path}: {reason}"));
    }
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}

fn check(path: &str, expected: &str, gpg: &[String]) -> Option<String> {
    let norm_expected = match normalize(expected) {
        Some(fingerprint) => fingerprint,
        None => return Some(format!("not a 40-digit key fingerprint: {}", py_repr(expected))),
    };
    let colons = match show_keys(path, gpg) {
        Ok(colons) => colons,
        Err(error) => return Some(error),
    };
    if colons
        .lines()
        .any(|line| matches!(line.split(':').next(), Some("sec") | Some("ssb")))
    {
        return Some(format!(
            "{path} holds secret key material; expected a public key only"
        ));
    }
    let found = primary_fingerprints(&colons);
    if found.is_empty() {
        return Some(format!("{path} holds no public key"));
    }
    if found.len() > 1 {
        let labels: Vec<&str> = found
            .iter()
            .map(|fp| if fp.is_empty() { "<missing>" } else { fp.as_str() })
            .collect();
        return Some(format!(
            "{path} holds {} primary keys ({}); expected only {norm_expected}",
            found.len(),
            labels.join(", ")
        ));
    }
    if found[0] != norm_expected {
        let got = if found[0].is_empty() {
            "<missing>".to_string()
        } else {
            found[0].clone()
        };
        return Some(format!("{path} is key {got}, expected {norm_expected}"));
    }
    None
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() == 1 && (args[0] == "-h" || args[0] == "--help") {
        println!("{HELP}");
        return;
    }
    if args.len() != 2 {
        eprintln!("usage: check-apt-key KEYFILE FINGERPRINT");
        process::exit(2);
    }
    let path = &args[0];
    let fingerprint = &args[1];
    let expected = match normalize(fingerprint) {
        Some(fingerprint) => fingerprint,
        None => {
            eprintln!("not a 40-digit key fingerprint: {}", py_repr(fingerprint));
            process::exit(2);
        }
    };
    if !Path::new(path).is_file() {
        eprintln!("no such key file: {path}");
        process::exit(1);
    }
    let gpg = vec!["gpg".to_string()];
    if let Some(problem) = check(path, &expected, &gpg) {
        eprintln!("apt key check failed: {problem}");
        process::exit(1);
    }
    println!("{path}: key {expected}");
}
