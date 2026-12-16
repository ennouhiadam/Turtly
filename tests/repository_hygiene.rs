use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy)]
enum Kind {
    Rust,
    Turtly,
    Hash,
    Batch,
    Registry,
    Xml,
    Markdown,
}

#[test]
fn repository_contains_no_comments() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut errors = Vec::new();
    walk(root, root, &mut errors);
    assert!(
        errors.is_empty(),
        "comments are not allowed:\n{}",
        errors.join("\n")
    );
}

#[test]
fn markdown_filenames_are_lowercase() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut errors = Vec::new();
    collect_uppercase_markdown(root, root, &mut errors);
    assert!(
        errors.is_empty(),
        "markdown filenames must be lowercase:\n{}",
        errors.join("\n")
    );
}

#[test]
fn history_has_no_sensitive_data() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    if !root.join(".git").exists() {
        return;
    }
    let output = Command::new("git")
        .args([
            "log",
            "--all",
            "--pretty=fuller",
            "-p",
            "--no-color",
            "--",
            ".",
            ":(exclude)tests/repository_hygiene.rs",
        ])
        .current_dir(root)
        .output()
        .expect("git should run");
    assert!(output.status.success(), "git log should work");
    let text = String::from_utf8_lossy(&output.stdout);
    let lower = text.to_ascii_lowercase();
    let markers = [
        concat!("/", "home/"),
        concat!("begin openssh ", "private key"),
        concat!("begin rsa ", "private key"),
        concat!("begin ", "private key"),
        concat!("begin ", "certificate"),
        concat!("gh", "p_"),
        concat!("github_", "pat_"),
        concat!("ak", "ia"),
        concat!("ssh-", "rsa "),
        concat!("ssh-", "ed25519 "),
    ];
    for marker in markers {
        assert!(
            !lower.contains(marker),
            "history contains a sensitive marker: {marker}"
        );
    }
    for token in text.split(|ch: char| {
        !(ch.is_ascii_alphanumeric() || matches!(ch, '@' | '.' | '_' | '%' | '+' | '-'))
    }) {
        let Some((local, domain)) = token.rsplit_once('@') else {
            continue;
        };
        if local.is_empty() || !domain.contains('.') {
            continue;
        }
        let allowed = token.ends_with("@users.noreply.github.com")
            || token.ends_with("@example.invalid")
            || token.ends_with("@2x.png")
            || token.ends_with("@3x.png")
            || token.ends_with("@1x.png")
            || token.ends_with("@github.com");
        assert!(
            allowed,
            "history contains an email address that is not a project address"
        );
    }
}

fn collect_uppercase_markdown(root: &Path, dir: &Path, errors: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if matches!(name, ".git" | "target" | "dist" | "squashfs-root" | "tmp") {
                continue;
            }
            collect_uppercase_markdown(root, &path, errors);
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) != Some("md") {
            continue;
        }
        if name != name.to_lowercase() {
            let relative = path.strip_prefix(root).unwrap_or(&path);
            let governance = matches!(
                relative.to_str(),
                Some("CONTRIBUTING.md" | "CODE_OF_CONDUCT.md" | "SECURITY.md")
            );
            if !governance {
                errors.push(relative.display().to_string());
            }
        }
    }
}

fn walk(root: &Path, dir: &Path, errors: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if matches!(name, ".git" | "target" | "dist" | "squashfs-root" | "tmp") {
                continue;
            }
            walk(root, &path, errors);
            continue;
        }
        if name == "Cargo.lock" {
            continue;
        }
        let Some(kind) = kind_of(&path) else {
            continue;
        };
        check_file(root, &path, kind, errors);
    }
}

fn kind_of(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_str()?;
    if name == "PKGBUILD" || name.ends_with(".install") {
        return Some(Kind::Hash);
    }
    if name == ".gitignore" || name == "Cargo.lock" {
        return Some(Kind::Hash);
    }
    if path.extension().is_none() {
        if let Ok(text) = fs::read_to_string(path) {
            if text.starts_with("#!") {
                return Some(Kind::Hash);
            }
        }
    }
    match path.extension()?.to_str()? {
        "rs" => Some(Kind::Rust),
        "trtl" => Some(Kind::Turtly),
        "toml" | "yml" | "yaml" | "lock" | "py" | "sh" | "desktop" | "gitignore" => {
            Some(Kind::Hash)
        }
        "bat" | "cmd" => Some(Kind::Batch),
        "reg" => Some(Kind::Registry),
        "xml" => Some(Kind::Xml),
        "md" => Some(Kind::Markdown),
        _ => None,
    }
}

fn check_file(root: &Path, path: &Path, kind: Kind, errors: &mut Vec<String>) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let relative = path.strip_prefix(root).unwrap_or(path).display();
    let result = match kind {
        Kind::Rust => rust_comment_line(&text),
        Kind::Turtly => turtly_comment_line(&text),
        Kind::Hash => hash_comment_line(&text),
        Kind::Batch => batch_comment_line(&text),
        Kind::Registry => registry_comment_line(&text),
        Kind::Xml => xml_comment_line(&text),
        Kind::Markdown => markdown_comment_line(&text),
    };
    if let Some(line) = result {
        errors.push(format!("{relative}:{line}"));
    }
}

fn rust_comment_line(src: &str) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return Some(line);
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            return Some(line);
        }
        if b == b'"' || (b == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'"') {
            if b == b'b' {
                i += 1;
            }
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    if bytes[i] == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            continue;
        }
        if b == b'r' || (b == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'r') {
            let mut j = if b == b'b' { i + 2 } else { i + 1 };
            let mut hashes = 0usize;
            while j < bytes.len() && bytes[j] == b'#' {
                hashes += 1;
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                j += 1;
                let closing = format!("\"{}", "#".repeat(hashes));
                if let Some(offset) = src[j..].find(&closing) {
                    let end = j + offset + closing.len();
                    line += src[j..end].matches('\n').count();
                    i = end;
                    continue;
                }
            }
        }
        if b == b'\'' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                let mut j = i + 2;
                if j + 1 < bytes.len() && bytes[j] == b'u' && bytes[j + 1] == b'{' {
                    if let Some(end) = src[j + 2..].find('}') {
                        j += 2 + end + 1;
                    }
                } else {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'\'' {
                    i = j + 1;
                    continue;
                }
            } else if i + 1 < bytes.len() {
                let next = bytes[i + 1];
                let starts_name = next.is_ascii_alphabetic() || next == b'_';
                if next != b'\n'
                    && next != b'\''
                    && !starts_name
                    && i + 2 < bytes.len()
                    && bytes[i + 2] == b'\''
                {
                    i += 3;
                    continue;
                }
            }
        }
        i += 1;
    }
    None
}

fn turtly_comment_line(src: &str) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return Some(line);
        }
        if b == b'"' || b == b'\'' {
            let quote = b;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i] == quote {
                    i += 1;
                    break;
                } else {
                    if bytes[i] == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            continue;
        }
        i += 1;
    }
    None
}

fn hash_comment_line(src: &str) -> Option<usize> {
    for (index, raw) in src.lines().enumerate() {
        if index == 0 && raw.starts_with("#!") {
            continue;
        }
        let mut single = false;
        let mut double = false;
        let mut previous = '\0';
        for ch in raw.chars() {
            if ch == '\'' && !double {
                single = !single;
            } else if ch == '"' && !single {
                double = !double;
            } else if ch == '#' && !single && !double && previous != '$' {
                return Some(index + 1);
            }
            previous = ch;
        }
    }
    None
}

fn batch_comment_line(src: &str) -> Option<usize> {
    for (index, raw) in src.lines().enumerate() {
        let line = raw.trim_start().to_ascii_lowercase();
        if line.starts_with("rem ") || line == "rem" || line.starts_with("::") {
            return Some(index + 1);
        }
    }
    None
}

fn registry_comment_line(src: &str) -> Option<usize> {
    for (index, raw) in src.lines().enumerate() {
        if raw.trim_start().starts_with(';') {
            return Some(index + 1);
        }
    }
    None
}

fn xml_comment_line(src: &str) -> Option<usize> {
    src.find("<!--")
        .map(|offset| src[..offset].matches('\n').count() + 1)
}

fn markdown_comment_line(src: &str) -> Option<usize> {
    let mut in_code: Option<&str> = None;
    let mut start = 0usize;
    for (index, raw) in src.lines().enumerate() {
        let trimmed = raw.trim_start();
        if in_code.is_none() && (trimmed.starts_with("```turtly") || trimmed.starts_with("```rust"))
        {
            in_code = Some(if trimmed.starts_with("```turtly") {
                "turtly"
            } else {
                "rust"
            });
            start = index + 1;
            continue;
        }
        if in_code.is_some() && trimmed.starts_with("```") {
            in_code = None;
            continue;
        }
        if let Some(language) = in_code {
            if trimmed.contains("//") || (language == "rust" && trimmed.contains("/*")) {
                return Some(start + index + 1);
            }
        }
    }
    None
}
