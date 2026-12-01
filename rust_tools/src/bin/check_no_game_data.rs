use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

const HEAD: usize = 0x208;
const MAX_DEPTH: usize = 3;
const MAX_EXPANDED: usize = 64 << 20;
const MAX_MEMBERS: usize = 10000;
const CHUNK: usize = 1 << 20;

const MAGICS: &[(&str, usize, &[u8])] = &[
    ("RPF9 archive", 0, b"9FPR"),
    ("RPF9 archive", 0, b"RPF9"),
    ("TTPF texture pool", 0, b"TTPF"),
    ("local BCPack predictor profile", 0, b"BCPHIST1"),
    ("RAGE resource", 0, b"RSC7"),
    ("RAGE resource", 0, b"RSC8"),
    ("RAGE resource", 0, b"RSCC"),
    ("RAGE page directory", 0, b"0DRP"),
    ("RBF0 tree", 0, b"RBF0"),
    ("XBCH shader container", 0, b"XBCH"),
    ("FSSM shader", 0, b"FSSM"),
    ("DXBC container", 0, b"DXBC"),
    ("SPIR-V module", 0, b"\x03\x02\x23\x07"),
    ("SPIR-V module", 0, b"\x07\x23\x02\x03"),
    ("DDS texture", 0, b"DDS "),
    ("AWC audio bank", 0, b"ADAT"),
    ("AWC audio bank", 0, b"TADA"),
    ("AWC audio bank", 0, b"AWC\x00"),
    ("PSIN metadata container", 0, b"PSIN"),
    ("PAMH heightmap", 0, b"PAMH"),
    ("MHIU heightmap", 0, b"MHIU"),
    ("SPS1 shader-preset table", 0, b"SPS1"),
    ("SGD5 effects database", 0, b"SGD5"),
    ("RDS5 texture container", 0, b"RDS5"),
    ("YSC compiled script", 0, b"YSC\x00"),
    ("MoVE animation container", 0, b"MoVE"),
    ("SKEL_ bone table", 0, b"SKEL_"),
    ("SCRP compiled script", 0, b"SCRP"),
    ("JSAV story save", 0, b"JSAV"),
    ("ASAV save record", 0, b"ASAV"),
    ("SLAYER1 packed save", 0, b"SLAYER1\0"),
    ("LPK1 world staging pack", 0, b"LPK1"),
    ("Ogg stream", 0, b"OggS"),
    ("Bink 2 video", 0, b"KB2"),
    ("Bink video", 0, b"BIK"),
    ("glTF binary", 0, b"glTF"),
    ("XVD image", 0x200, b"msft-xvd"),
];

const OPAQUE: &[(&str, &[u8])] = &[
    ("7-Zip archive", b"7z\xbc\xaf\x27\x1c"),
    ("Zstandard stream", b"\x28\xb5\x2f\xfd"),
    ("RAR archive", b"Rar!\x1a\x07"),
];

#[derive(Debug)]
enum LookError {
    TooLarge,
    Failed,
}

#[derive(Debug)]
enum GitError {
    Spawn(io::Error),
    Status(Option<i32>, Vec<u8>),
}

struct Budget {
    bytes: usize,
    members: usize,
}

impl Budget {
    fn new() -> Self {
        Self {
            bytes: MAX_EXPANDED,
            members: MAX_MEMBERS,
        }
    }

    fn spool<R: Read>(&mut self, reader: &mut R) -> Result<Vec<u8>, LookError> {
        let mut out = Vec::new();
        loop {
            let limit = CHUNK.min(self.bytes.saturating_add(1));
            let mut chunk = vec![0; limit];
            let n = reader.read(&mut chunk).map_err(|_| LookError::Failed)?;
            if n == 0 {
                break;
            }
            if n > self.bytes {
                return Err(LookError::TooLarge);
            }
            self.bytes -= n;
            out.extend_from_slice(&chunk[..n]);
        }
        Ok(out)
    }

    fn member(&mut self) -> Result<(), LookError> {
        if self.members == 0 {
            return Err(LookError::TooLarge);
        }
        self.members -= 1;
        Ok(())
    }
}

fn classify(head: &[u8], pe_signature: Option<&[u8]>) -> Option<&'static str> {
    for &(name, offset, magic) in MAGICS {
        if head.get(offset..offset.saturating_add(magic.len())) == Some(magic) {
            return Some(name);
        }
    }
    if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WAVE") {
        return Some("RIFF WAVE audio");
    }
    if head.starts_with(b"MZ") && pe_signature == Some(b"PE\0\0") {
        return Some("PE executable");
    }
    None
}

fn read_head_from<R: Read + Seek>(reader: &mut R) -> io::Result<(Vec<u8>, Option<Vec<u8>>)> {
    let mut buf = vec![0u8; HEAD];
    let mut len = 0;
    while len < HEAD {
        let n = reader.read(&mut buf[len..])?;
        if n == 0 {
            break;
        }
        len += n;
    }
    buf.truncate(len);
    if !buf.starts_with(b"MZ") || buf.len() < 0x40 {
        return Ok((buf, None));
    }
    let offset = u32::from_le_bytes([buf[0x3c], buf[0x3d], buf[0x3e], buf[0x3f]]) as u64;
    if offset + 4 <= buf.len() as u64 {
        let start = offset as usize;
        let signature = buf[start..start + 4].to_vec();
        return Ok((buf, Some(signature)));
    }
    reader.seek(SeekFrom::Start(offset))?;
    let mut signature = Vec::new();
    let mut bytes = [0u8; 4];
    while signature.len() < 4 {
        let n = reader.read(&mut bytes[signature.len()..])?;
        if n == 0 {
            break;
        }
        signature.extend_from_slice(&bytes[..n]);
    }
    Ok((buf, Some(signature)))
}

fn parse_octal(field: &[u8]) -> Option<u64> {
    let start = field.iter().position(|&b| b != b' ' && b != 0)?;
    let end = field
        .iter()
        .rposition(|&b| b != b' ' && b != 0)
        .map(|i| i + 1)?;
    let mut value = 0u64;
    for &b in &field[start..end] {
        if !(b'0'..=b'7').contains(&b) {
            return None;
        }
        value = value.checked_mul(8)?.checked_add((b - b'0') as u64)?;
    }
    Some(value)
}

fn valid_v7_tar(head: &[u8]) -> bool {
    if head.len() < 512 {
        return false;
    }
    let name = &head[..100];
    if name.iter().all(|&b| b == 0) {
        return false;
    }
    let checksum = match parse_octal(&head[148..156]) {
        Some(value) => value,
        None => return false,
    };
    if parse_octal(&head[124..136]).is_none() {
        return false;
    }
    let mut unsigned = 0u64;
    let mut signed = 0i64;
    for (i, &b) in head[..512].iter().enumerate() {
        let value = if (148..156).contains(&i) { b' ' } else { b };
        unsigned += value as u64;
        signed += (value as i8) as i64;
    }
    checksum == unsigned || checksum as i64 == signed
}

fn printable(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

fn is_zip<R: Read + Seek>(reader: &mut R) -> bool {
    if reader.seek(SeekFrom::Start(0)).is_err() {
        return false;
    }
    zip::ZipArchive::new(&mut *reader).is_ok()
}

fn archive_kind<R: Read + Seek>(reader: &mut R, head: &[u8]) -> Option<&'static str> {
    if head.starts_with(b"\x1f\x8b") {
        return Some("gzip stream");
    }
    if head.starts_with(b"BZh") {
        return Some("bzip2 stream");
    }
    if head.starts_with(b"\xfd7zXZ\x00") {
        return Some("xz stream");
    }
    if head.get(257..262) == Some(b"ustar") || valid_v7_tar(head) {
        return Some("tar archive");
    }
    if head.starts_with(b"PK\x03\x04") || is_zip(reader) {
        return Some("zip archive");
    }
    None
}

fn look_into<R: Read>(
    reader: &mut R,
    depth: usize,
    budget: &mut Budget,
) -> Result<Option<String>, LookError> {
    let data = budget.spool(reader)?;
    let mut cursor = Cursor::new(data);
    let first = read_head_from(&mut cursor).map_err(|_| LookError::Failed)?;
    classify_open(&mut cursor, first, depth + 1, budget)
}

fn inspect_archive<R: Read + Seek>(
    reader: &mut R,
    kind: &str,
    depth: usize,
    budget: &mut Budget,
) -> Result<Option<String>, LookError> {
    reader.seek(SeekFrom::Start(0)).map_err(|_| LookError::Failed)?;
    if kind == "zip archive" {
        let mut archive = zip::ZipArchive::new(&mut *reader).map_err(|_| LookError::Failed)?;
        for index in 0..archive.len() {
            budget.member()?;
            let mut member = archive.by_index(index).map_err(|_| LookError::Failed)?;
            if member.is_dir() {
                continue;
            }
            let name = member.name().to_string();
            if let Some(inner) = look_into(&mut member, depth, budget)? {
                return Ok(Some(format!("{} in {kind} ({})", inner, printable(&name))));
            }
        }
        return Ok(None);
    }
    if kind == "tar archive" {
        let mut archive = tar::Archive::new(&mut *reader);
        let entries = archive.entries().map_err(|_| LookError::Failed)?;
        for entry in entries {
            budget.member()?;
            let mut member = entry.map_err(|_| LookError::Failed)?;
            if !member.header().entry_type().is_file() {
                continue;
            }
            let name = String::from_utf8_lossy(&member.path_bytes()).into_owned();
            if let Some(inner) = look_into(&mut member, depth, budget)? {
                return Ok(Some(format!("{} in {kind} ({})", inner, printable(&name))));
            }
        }
        return Ok(None);
    }
    let inner = if kind == "gzip stream" {
        let mut decoder = flate2::read::GzDecoder::new(&mut *reader);
        look_into(&mut decoder, depth, budget)?
    } else if kind == "bzip2 stream" {
        let mut decoder = bzip2::read::BzDecoder::new(&mut *reader);
        look_into(&mut decoder, depth, budget)?
    } else {
        let mut decoder = xz2::read::XzDecoder::new(&mut *reader);
        look_into(&mut decoder, depth, budget)?
    };
    Ok(inner.map(|name| format!("{name} in {kind}")))
}

fn classify_open<R: Read + Seek>(
    reader: &mut R,
    first: (Vec<u8>, Option<Vec<u8>>),
    depth: usize,
    budget: &mut Budget,
) -> Result<Option<String>, LookError> {
    let head = &first.0;
    if let Some(name) = classify(head, first.1.as_deref()) {
        return Ok(Some(name.to_string()));
    }
    for &(kind, magic) in OPAQUE {
        if head.starts_with(magic) {
            return Ok(Some(format!("{kind} (contents can't be checked)")));
        }
    }
    let kind = match archive_kind(reader, head) {
        Some(kind) => kind,
        None => return Ok(None),
    };
    if depth >= MAX_DEPTH {
        return Ok(Some(format!(
            "{kind} nested more than {MAX_DEPTH} deep (contents can't be checked)"
        )));
    }
    match inspect_archive(reader, kind, depth, budget) {
        Ok(inner) => Ok(inner),
        Err(LookError::TooLarge) => Ok(Some(format!(
            "{kind} too large to check (over {} MiB expanded or {} members; contents can't be checked)",
            MAX_EXPANDED >> 20,
            MAX_MEMBERS
        ))),
        Err(LookError::Failed) => Ok(Some(format!(
            "{kind} that can't be opened (contents can't be checked)"
        ))),
    }
}

fn classify_file(path: &Path) -> io::Result<Option<String>> {
    let mut file = File::open(path)?;
    let first = read_head_from(&mut file)?;
    let mut budget = Budget::new();
    match classify_open(&mut file, first, 0, &mut budget) {
        Ok(value) => Ok(value),
        Err(LookError::TooLarge) | Err(LookError::Failed) => Ok(None),
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !out.is_absolute() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn relative_path(path: &Path, base: &Path) -> Option<PathBuf> {
    let path = normalize(path);
    let base = normalize(base);
    let path_parts: Vec<Component> = path.components().collect();
    let base_parts: Vec<Component> = base.components().collect();
    let mut common = 0;
    while common < path_parts.len()
        && common < base_parts.len()
        && path_parts[common] == base_parts[common]
    {
        common += 1;
    }
    let mut out = PathBuf::new();
    for component in &base_parts[common..] {
        if matches!(component, Component::Normal(_) | Component::ParentDir | Component::CurDir) {
            out.push("..");
        } else {
            return None;
        }
    }
    for component in &path_parts[common..] {
        out.push(component.as_os_str());
    }
    Some(out)
}

fn display(path: &Path) -> String {
    let cwd = env::current_dir().unwrap_or_default();
    let relative = if path.is_absolute() {
        relative_path(path, &cwd).unwrap_or_else(|| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    normalize(&relative)
        .to_string_lossy()
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn tracked_files(root: &Path) -> Result<Vec<PathBuf>, GitError> {
    let output = Command::new("git")
        .arg("ls-files")
        .arg("-z")
        .current_dir(root)
        .output()
        .map_err(GitError::Spawn)?;
    if !output.status.success() {
        return Err(GitError::Status(output.status.code(), output.stderr));
    }
    let names = String::from_utf8_lossy(&output.stdout);
    Ok(names
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(|name| root.join(name))
        .collect())
}

fn git_error(error: &GitError) -> String {
    match error {
        GitError::Spawn(error) => error_text(error),
        GitError::Status(code, stderr) => {
            let text = String::from_utf8_lossy(stderr);
            text.lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("exit status {}", code.unwrap_or(-1)))
        }
    }
}

fn error_text(error: &io::Error) -> String {
    let text = error.to_string();
    if let Some(index) = text.rfind(" (os error ") {
        return text[..index].to_string();
    }
    text
}

fn check(paths: &[PathBuf], explicit: bool, unreadable: &mut Vec<(PathBuf, String)>) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for path in paths {
        if explicit {
            match fs::symlink_metadata(path) {
                Ok(metadata) if metadata.file_type().is_file() => {}
                Ok(_) => {
                    unreadable.push((path.clone(), "not a regular file".to_string()));
                    continue;
                }
                Err(error) => {
                    unreadable.push((path.clone(), error_text(&error)));
                    continue;
                }
            }
        } else {
            match fs::symlink_metadata(path) {
                Ok(metadata) if metadata.file_type().is_file() => {}
                _ => continue,
            }
        }
        match classify_file(path) {
            Ok(Some(name)) => found.push((path.clone(), name)),
            Ok(None) => {}
            Err(error) => unreadable.push((path.clone(), error_text(&error))),
        }
    }
    found
}

fn main() {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let explicit = !args.is_empty();
    let paths: Vec<PathBuf> = if explicit {
        args.into_iter().map(PathBuf::from).collect()
    } else {
        let root = env::current_dir().unwrap_or_default();
        match tracked_files(&root) {
            Ok(paths) => paths,
            Err(error) => {
                eprintln!(
                    "check_no_game_data: cannot list the tracked files with git: {}",
                    git_error(&error)
                );
                std::process::exit(2);
            }
        }
    };
    let mut unreadable = Vec::new();
    let found = check(&paths, explicit, &mut unreadable);
    for (path, name) in &found {
        println!("{}: {}", display(path), name);
    }
    for (path, error) in &unreadable {
        eprintln!("check_no_game_data: cannot read {}: {}", display(path), error);
    }
    if !found.is_empty() {
        eprintln!(
            "{} file(s) start like game data. Remove them; see CONTRIBUTING.md.",
            found.len()
        );
        std::process::exit(1);
    }
    if !unreadable.is_empty() {
        std::process::exit(2);
    }
}
