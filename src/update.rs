use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MANIFEST_URL: &str =
    "https://github.com/ennouhiadam/Turtly/releases/latest/download/turtly-manifest.txt";
pub const DOWNLOAD_BASE: &str = "https://github.com/ennouhiadam/Turtly/releases/latest/download/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub file: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    pub extension: String,
    pub release: Option<String>,
    pub assets: BTreeMap<String, Asset>,
}

impl Manifest {
    pub fn asset(&self, platform: &str) -> Option<&Asset> {
        self.assets.get(platform)
    }

    pub fn vsix(&self) -> Option<&Asset> {
        self.assets.get("vsix")
    }
}

pub fn manifest_url() -> String {
    env::var("TURTLY_MANIFEST_URL").unwrap_or_else(|_| MANIFEST_URL.to_string())
}

pub fn download_base() -> String {
    let value = env::var("TURTLY_DOWNLOAD_BASE").unwrap_or_else(|_| DOWNLOAD_BASE.to_string());
    if value.ends_with('/') {
        value
    } else {
        format!("{value}/")
    }
}

pub fn platform_key() -> Result<&'static str, String> {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") => Ok("linux-x86_64"),
        ("windows", "x86_64") => Ok("windows-x86_64"),
        ("macos", "x86_64") => Ok("macos-x86_64"),
        ("macos", "aarch64") => Ok("macos-arm64"),
        (os, arch) => Err(format!(
            "Oops! Updates are not available for {os} on {arch} yet."
        )),
    }
}

pub fn fetch_manifest() -> Result<Manifest, String> {
    let url = manifest_url();
    let text = fetch_text(&url)?;
    Manifest::parse(&text)
}

pub fn run_update() -> Result<i32, String> {
    let manifest = fetch_manifest()?;
    let current = crate::cli::version_text();
    if !is_newer(&manifest.version, &current) {
        println!("Turtly {current} is up to date.");
        if let Some(release) = &manifest.release {
            println!("Release page: {release}");
        }
        return Ok(0);
    }
    let platform = platform_key()?;
    let asset = manifest.asset(platform).ok_or_else(|| {
        format!(
            "Oops! Release {} has no build for {platform}.",
            manifest.version
        )
    })?;
    let executable =
        env::current_exe().map_err(|error| format!("Oops! I couldn't find myself: {error}"))?;
    let executable = fs::canonicalize(&executable).unwrap_or(executable);
    println!("Updating Turtly {current} to {}.", manifest.version);
    println!("Downloading {}", asset.file);
    let temporary = temporary_path(&executable)?;
    if let Err(error) = download(&format!("{}{}", download_base(), asset.file), &temporary) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    let bytes = fs::read(&temporary)
        .map_err(|error| format!("Oops! I couldn't read the download: {error}"))?;
    let actual = sha256_hex(&bytes);
    if actual != asset.sha256 {
        let _ = fs::remove_file(&temporary);
        return Err(
            "Oops! The downloaded update did not match its SHA-256 checksum. Nothing was changed."
                .to_string(),
        );
    }
    set_executable(&temporary)?;
    if let Err(error) = replace_executable(&executable, &temporary) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    println!("Updated to Turtly {}.", manifest.version);
    println!("Run `turtly --version` to confirm.");
    Ok(0)
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut version = None;
        let mut extension = None;
        let mut release = None;
        let mut files = BTreeMap::new();
        let mut hashes = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!(
                    "The update manifest has an invalid line: `{line}`."
                ));
            };
            let key = key.trim();
            let value = value.trim();
            if key == "version" {
                version = Some(value.to_string());
            } else if key == "extension" {
                extension = Some(value.to_string());
            } else if key == "release" {
                release = Some(value.to_string());
            } else if let Some(name) = key.strip_suffix(".file") {
                files.insert(name.to_string(), value.to_string());
            } else if let Some(name) = key.strip_suffix(".sha256") {
                hashes.insert(name.to_string(), value.to_ascii_lowercase());
            }
        }
        let version = version.ok_or_else(|| "The update manifest has no version.".to_string())?;
        if version.is_empty()
            || !version
                .chars()
                .all(|value| value.is_ascii_digit() || value == '.')
        {
            return Err(format!(
                "The update manifest has an invalid version `{version}`."
            ));
        }
        let extension =
            extension.ok_or_else(|| "The update manifest has no extension version.".to_string())?;
        let mut assets = BTreeMap::new();
        for (name, file) in files {
            let hash = hashes
                .remove(&name)
                .ok_or_else(|| format!("The update manifest has no checksum for `{name}`."))?;
            validate_hash(&hash)?;
            assets.insert(name, Asset { file, sha256: hash });
        }
        if !assets.contains_key("vsix") {
            return Err("The update manifest has no editor extension package.".to_string());
        }
        Ok(Self {
            version,
            extension,
            release,
            assets,
        })
    }
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    version_parts(candidate) > version_parts(current)
}

fn version_parts(text: &str) -> Vec<u64> {
    let text = text.trim().trim_start_matches('v');
    let mut parts = Vec::new();
    for part in text.split('.') {
        let digits: String = part
            .chars()
            .take_while(|value| value.is_ascii_digit())
            .collect();
        if digits.is_empty() {
            break;
        }
        parts.push(digits.parse().unwrap_or(0));
    }
    while parts.len() > 1 && parts.last() == Some(&0) {
        parts.pop();
    }
    parts
}

fn validate_hash(hash: &str) -> Result<(), String> {
    if hash.len() == 64 && hash.chars().all(|value| value.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(format!(
            "The update manifest has an invalid checksum `{hash}`."
        ))
    }
}

pub fn fetch_text(url: &str) -> Result<String, String> {
    validate_url(url)?;
    if let Some(curl) = which("curl") {
        let output = command(
            &curl,
            &["-fsSL", "--connect-timeout", "20", "--max-time", "120", url],
        )
        .output()
        .map_err(|error| format!("Oops! I couldn't run curl: {error}"))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).to_string());
        }
        return Err(format!(
            "Oops! I couldn't check for updates: {}",
            output_text(&output).trim()
        ));
    }
    if let Some(wget) = which("wget") {
        let output = command(&wget, &["-qO-", url])
            .output()
            .map_err(|error| format!("Oops! I couldn't run wget: {error}"))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).to_string());
        }
        return Err(format!(
            "Oops! I couldn't check for updates: {}",
            output_text(&output).trim()
        ));
    }
    if cfg!(windows) {
        if let Some(shell) = which("powershell").or_else(|| which("pwsh")) {
            let script = format!(
                "(Invoke-WebRequest -UseBasicParsing -Uri '{}').Content",
                escape_powershell(url)
            );
            let output = command(
                &shell,
                &[
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    &script,
                ],
            )
            .output()
            .map_err(|error| format!("Oops! I couldn't run PowerShell: {error}"))?;
            if output.status.success() {
                return Ok(String::from_utf8_lossy(&output.stdout).to_string());
            }
            return Err(format!(
                "Oops! I couldn't check for updates: {}",
                output_text(&output).trim()
            ));
        }
    }
    Err("Oops! I need curl, wget, or PowerShell to check for updates.".to_string())
}

pub fn download(url: &str, path: &Path) -> Result<(), String> {
    validate_url(url)?;
    if let Some(curl) = which("curl") {
        let output = command(
            &curl,
            &[
                "-fL",
                "--connect-timeout",
                "20",
                "--max-time",
                "600",
                "-o",
                &path.to_string_lossy(),
                url,
            ],
        )
        .output()
        .map_err(|error| format!("Oops! I couldn't run curl: {error}"))?;
        if output.status.success() {
            return Ok(());
        }
        return Err(format!(
            "Oops! The download failed: {}",
            output_text(&output).trim()
        ));
    }
    if let Some(wget) = which("wget") {
        let output = command(&wget, &["-q", "-O", &path.to_string_lossy(), url])
            .output()
            .map_err(|error| format!("Oops! I couldn't run wget: {error}"))?;
        if output.status.success() {
            return Ok(());
        }
        return Err(format!(
            "Oops! The download failed: {}",
            output_text(&output).trim()
        ));
    }
    if cfg!(windows) {
        if let Some(shell) = which("powershell").or_else(|| which("pwsh")) {
            let script = format!(
                "Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'",
                escape_powershell(url),
                escape_powershell(&path.to_string_lossy())
            );
            let output = command(
                &shell,
                &[
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    &script,
                ],
            )
            .output()
            .map_err(|error| format!("Oops! I couldn't run PowerShell: {error}"))?;
            if output.status.success() {
                return Ok(());
            }
            return Err(format!(
                "Oops! The download failed: {}",
                output_text(&output).trim()
            ));
        }
    }
    Err("Oops! I need curl, wget, or PowerShell to download the update.".to_string())
}

fn validate_url(url: &str) -> Result<(), String> {
    if url.starts_with("https://") || url.starts_with("http://") {
        Ok(())
    } else {
        Err(format!("Oops! `{url}` is not an HTTP or HTTPS address."))
    }
}

fn escape_powershell(value: &str) -> String {
    value.replace('\'', "''")
}

fn output_text(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    let errors = String::from_utf8_lossy(&output.stderr);
    if !errors.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&errors);
    }
    text
}

fn command(program: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command.args(args);
    hide_console(&mut command);
    command
}

#[cfg(target_os = "windows")]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x08000000);
}

#[cfg(not(target_os = "windows"))]
fn hide_console(_command: &mut Command) {}

fn which(name: &str) -> Option<PathBuf> {
    let extensions: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    if let Some(path) = env::var_os("PATH") {
        for directory in env::split_paths(&path) {
            for extension in extensions {
                let candidate = directory.join(format!("{name}{extension}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn temporary_path(executable: &Path) -> Result<PathBuf, String> {
    let parent = executable
        .parent()
        .ok_or_else(|| "Oops! I couldn't find my install folder.".to_string())?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("Oops! I couldn't read the clock: {error}"))?
        .as_nanos();
    Ok(parent.join(format!(".turtly-update-{}-{nanos}", std::process::id())))
}

fn replace_executable(executable: &Path, replacement: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let backup = executable.with_file_name(format!(
            "{}.old",
            executable
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("turtly.exe")
        ));
        let _ = fs::remove_file(&backup);
        fs::rename(executable, &backup).map_err(|error| {
            format!(
                "Oops! I couldn't replace {}: {error}. Run the Turtly installer instead.",
                executable.display()
            )
        })?;
        if let Err(error) = fs::copy(replacement, executable) {
            let _ = fs::rename(&backup, executable);
            return Err(format!(
                "Oops! I couldn't write the new Turtly: {error}. The old version was restored."
            ));
        }
        let _ = fs::remove_file(&backup);
    }
    #[cfg(not(windows))]
    {
        fs::rename(replacement, executable).map_err(|error| {
            format!(
                "Oops! I couldn't replace {}: {error}. Run the Turtly installer instead.",
                executable.display()
            )
        })?;
    }
    Ok(())
}

fn set_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(path)
            .map_err(|error| format!("Oops! I couldn't read {}: {error}", path.display()))?
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).map_err(|error| {
            format!(
                "Oops! I couldn't make {} executable: {error}",
                path.display()
            )
        })?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[allow(clippy::chunks_exact_to_as_chunks)]
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (index, word) in w.iter_mut().take(16).enumerate() {
            let start = index * 4;
            *word = u32::from_be_bytes(chunk[start..start + 4].try_into().unwrap());
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (index, word) in h.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{is_newer, sha256_hex, Manifest};

    const SAMPLE: &str = "version=26.52.0\nextension=0.2.0\nrelease=https://example.test/tag/v26.52.0\nlinux-x86_64.file=Turtly-26.52.0-linux-x86_64\nlinux-x86_64.sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nvsix.file=turtly-0.2.0.vsix\nvsix.sha256=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n";

    #[test]
    fn manifest_reads_versions_and_assets() {
        let manifest = Manifest::parse(SAMPLE).unwrap();
        assert_eq!(manifest.version, "26.52.0");
        assert_eq!(manifest.extension, "0.2.0");
        assert_eq!(
            manifest.asset("linux-x86_64").unwrap().file,
            "Turtly-26.52.0-linux-x86_64"
        );
        assert_eq!(manifest.vsix().unwrap().file, "turtly-0.2.0.vsix");
    }

    #[test]
    fn ignores_extra_manifest_metadata() {
        let manifest = Manifest::parse(
            "version=26.51.2\nextension=0.2.0\ncommit=abc123\nrelease=https://example.test/tag/v26.51.2\nlinux-x86_64.file=turtly\nlinux-x86_64.sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nvsix.file=turtly-0.2.0.vsix\nvsix.sha256=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n",
        )
        .unwrap();
        assert_eq!(manifest.version, "26.51.2");
        assert_eq!(manifest.vsix().unwrap().file, "turtly-0.2.0.vsix");
    }

    #[test]
    fn manifest_rejects_a_missing_checksum() {
        let text = "version=26.52.0\nextension=0.2.0\nlinux-x86_64.file=turtly\n";
        assert!(Manifest::parse(text).is_err());
    }

    #[test]
    fn version_comparison_handles_release_suffixes() {
        assert!(is_newer("26.52.0", "26.51.2"));
        assert!(is_newer("26.51.2", "26.51.1"));
        assert!(!is_newer("26.51.0", "26.51.0"));
        assert!(!is_newer("26.50.9", "26.51.0"));
        assert!(is_newer("v27", "26.99"));
    }

    #[test]
    fn sha256_matches_a_known_value() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
