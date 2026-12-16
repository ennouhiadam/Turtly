use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_READ_BYTES: u64 = 64 * 1024 * 1024;

pub(crate) fn file_create(
    directory: &str,
    name: &str,
    contents: Option<&str>,
) -> Result<(), String> {
    let directory_path = resolve(directory)?;
    ensure_directory(&directory_path, directory)?;
    validate_name(name)?;
    let target = directory_path.join(name);
    match fs::symlink_metadata(&target) {
        Ok(_) => {
            return Err(format!(
                "`{name}` already exists in `{directory}`. Choose another name or use `.write(...)` on the file path."
            ))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "I couldn't check whether `{name}` exists in `{directory}`: {error}"
            ))
        }
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|error| format!("I couldn't create `{name}` in `{directory}`: {error}"))?;
    if let Some(text) = contents {
        if let Err(error) = file.write_all(text.as_bytes()) {
            drop(file);
            let _ = fs::remove_file(&target);
            return Err(format!(
                "I couldn't write `{name}` in `{directory}`: {error}"
            ));
        }
    }
    Ok(())
}

pub(crate) fn file_trash(directory: &str, name: &str) -> Result<(), String> {
    let directory_path = resolve(directory)?;
    ensure_directory(&directory_path, directory)?;
    validate_name(name)?;
    let target = directory_path.join(name);
    let metadata = fs::symlink_metadata(&target).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!("There is no file called `{name}` in `{directory}`.")
        } else {
            format!("I couldn't open `{name}` in `{directory}`: {error}")
        }
    })?;
    if !metadata.file_type().is_file() {
        return Err(format!(
            "`{name}` in `{directory}` isn't a regular file, so I won't trash it."
        ));
    }
    let root = trash_root()?;
    trash_into(&target, name, &root)
}

pub(crate) fn dir_list(directory: &str) -> Result<Vec<String>, String> {
    let directory_path = resolve(directory)?;
    ensure_directory(&directory_path, directory)?;
    let entries = fs::read_dir(&directory_path)
        .map_err(|error| format!("I couldn't list `{directory}`: {error}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("I couldn't list `{directory}`: {error}"))?;
        let name = entry.file_name();
        names.push(name.to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

pub(crate) fn file_read(file: &str) -> Result<String, String> {
    let path = resolve(file)?;
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!("There is no file at `{file}`.")
        } else {
            format!("I couldn't open `{file}`: {error}")
        }
    })?;
    if metadata.is_dir() {
        return Err(format!(
            "`{file}` is a folder, not a file. Use `.list()` to see what's inside it."
        ));
    }
    if !metadata.is_file() {
        return Err(format!(
            "`{file}` isn't a regular file, so I won't read it."
        ));
    }
    if metadata.len() > MAX_READ_BYTES {
        return Err(format!(
            "`{file}` is larger than 64 MiB, so I won't read it."
        ));
    }
    let bytes = fs::read(&path).map_err(|error| format!("I couldn't read `{file}`: {error}"))?;
    String::from_utf8(bytes)
        .map_err(|_| format!("`{file}` isn't UTF-8 text, so I can't read it as text."))
}

pub(crate) fn file_write(file: &str, contents: &str) -> Result<(), String> {
    let path = resolve(file)?;
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_dir() => {
            return Err(format!(
                "`{file}` is a folder, not a file. Use `.file.create(...)` to add a file to it."
            ))
        }
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err(format!(
                "`{file}` isn't a regular file, so I won't write to it."
            ))
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() && !parent.is_dir() {
                    return Err(format!(
                        "The folder for `{file}` doesn't exist. Create the folder first."
                    ));
                }
            }
        }
        Err(error) => return Err(format!("I couldn't open `{file}`: {error}")),
    }
    fs::write(&path, contents).map_err(|error| format!("I couldn't write `{file}`: {error}"))
}

pub fn resolve_path(path: &str) -> Result<PathBuf, String> {
    resolve(path)
}

pub fn validate_file_name(name: &str) -> Result<(), String> {
    validate_name(name)
}

fn resolve(path: &str) -> Result<PathBuf, String> {
    if path == "~" {
        return home_dir().ok_or_else(|| "I couldn't find your home folder for `~`.".to_string());
    }
    if let Some(rest) = path.strip_prefix("~/") {
        let home =
            home_dir().ok_or_else(|| "I couldn't find your home folder for `~`.".to_string())?;
        return Ok(home.join(rest));
    }
    if path.starts_with('~') {
        return Err(
            "A path can use `~` only by itself or before a slash, like `~/notes.txt`.".to_string(),
        );
    }
    Ok(PathBuf::from(path))
}

fn ensure_directory(path: &Path, original: &str) -> Result<(), String> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(format!("`{original}` is a file, not a folder.")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(format!("There is no folder at `{original}`."))
        }
        Err(error) => Err(format!("I couldn't open the folder `{original}`: {error}")),
    }
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("The file name can't be empty.".to_string());
    }
    if name == "." || name == ".." {
        return Err("The file name can't be `.` or `..`.".to_string());
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Err("The file name can't contain a slash, a backslash, or a null.".to_string());
    }
    Ok(())
}

fn home_dir() -> Option<PathBuf> {
    if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(home));
    }
    if let Some(profile) = env::var_os("USERPROFILE").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(profile));
    }
    let drive = env::var_os("HOMEDRIVE")?;
    let path = env::var_os("HOMEPATH")?;
    let mut home = PathBuf::from(drive);
    home.push(path);
    Some(home)
}

fn trash_override() -> Option<PathBuf> {
    env::var_os("TURTLY_TRASH_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[cfg(target_os = "linux")]
fn trash_root() -> Result<PathBuf, String> {
    if let Some(root) = trash_override() {
        return Ok(root);
    }
    let base = env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home_dir().map(|home| home.join(".local/share")))
        .ok_or_else(|| "I couldn't find a trash folder for this user.".to_string())?;
    Ok(base.join("Trash"))
}

#[cfg(target_os = "macos")]
fn trash_root() -> Result<PathBuf, String> {
    if let Some(root) = trash_override() {
        return Ok(root);
    }
    home_dir()
        .map(|home| home.join(".Trash"))
        .ok_or_else(|| "I couldn't find a trash folder for this user.".to_string())
}

#[cfg(target_os = "windows")]
fn trash_root() -> Result<PathBuf, String> {
    if let Some(root) = trash_override() {
        return Ok(root);
    }
    let base = env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(home_dir)
        .ok_or_else(|| "I couldn't find a trash folder for this user.".to_string())?;
    Ok(base.join("Turtly").join("Trash"))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn trash_root() -> Result<PathBuf, String> {
    if let Some(root) = trash_override() {
        return Ok(root);
    }
    home_dir()
        .map(|home| home.join(".turtly-trash"))
        .ok_or_else(|| "I couldn't find a trash folder for this user.".to_string())
}

fn trash_into(source: &Path, name: &str, root: &Path) -> Result<(), String> {
    let files = if cfg!(target_os = "macos") {
        root.to_path_buf()
    } else {
        root.join("files")
    };
    fs::create_dir_all(&files)
        .map_err(|error| format!("I couldn't prepare the trash folder: {error}"))?;
    let (slot, slot_name) = unique_slot(&files, name)?;
    let absolute = fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    move_file(source, &slot)?;
    if cfg!(target_os = "linux") {
        let info = root.join("info");
        fs::create_dir_all(&info)
            .map_err(|error| format!("I couldn't prepare the trash records: {error}"))?;
        let record = format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            percent_encode(&absolute.to_string_lossy()),
            utc_timestamp()
        );
        fs::write(info.join(format!("{slot_name}.trashinfo")), record).map_err(|error| {
            format!("I moved the file to the trash but couldn't write its trash record: {error}")
        })?;
    }
    Ok(())
}

fn unique_slot(files: &Path, name: &str) -> Result<(PathBuf, String), String> {
    for index in 0..10_000 {
        let candidate = if index == 0 {
            name.to_string()
        } else {
            format!("{name}.{index}")
        };
        let path = files.join(&candidate);
        match fs::symlink_metadata(&path) {
            Ok(_) => continue,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok((path, candidate))
            }
            Err(error) => {
                return Err(format!(
                    "I couldn't check the trash folder for `{candidate}`: {error}"
                ))
            }
        }
    }
    Err("The trash already has too many files with that name.".to_string())
}

fn move_file(source: &Path, destination: &Path) -> Result<(), String> {
    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(rename_error) => {
            fs::copy(source, destination).map_err(|copy_error| {
                format!(
                    "I couldn't move the file to the trash: {rename_error}. Copying it also failed: {copy_error}"
                )
            })?;
            fs::remove_file(source).map_err(|remove_error| {
                format!(
                    "I copied the file to the trash but couldn't remove the original: {remove_error}"
                )
            })
        }
    }
}

fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        let keep = byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn utc_timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let time = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        time / 3_600,
        (time % 3_600) / 60,
        time % 60
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_position = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_position + 2) / 5 + 1) as u32;
    let month = if month_position < 10 {
        month_position + 3
    } else {
        month_position - 9
    } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!(
            "turtly-filesystem-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn creates_reads_writes_lists_and_trashes() {
        let root = temp_dir("roundtrip");
        let root_text = root.to_str().unwrap();
        file_create(root_text, "notes.txt", Some("hello")).unwrap();
        assert_eq!(
            file_read(&root.join("notes.txt").to_string_lossy()).unwrap(),
            "hello"
        );
        file_write(&root.join("notes.txt").to_string_lossy(), "hello again").unwrap();
        assert_eq!(
            file_read(&root.join("notes.txt").to_string_lossy()).unwrap(),
            "hello again"
        );
        fs::create_dir(root.join("sub")).unwrap();
        assert_eq!(
            dir_list(root_text).unwrap(),
            vec!["notes.txt".to_string(), "sub".to_string()]
        );
        let trash = temp_dir("trash");
        trash_into(&root.join("notes.txt"), "notes.txt", &trash).unwrap();
        assert!(!root.join("notes.txt").exists());
        if cfg!(target_os = "macos") {
            assert!(trash.join("notes.txt").exists());
        } else {
            assert!(trash.join("files/notes.txt").exists());
        }
        if cfg!(target_os = "linux") {
            assert!(trash.join("info/notes.txt.trashinfo").exists());
        }
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&trash).unwrap();
    }

    #[test]
    fn rejects_child_paths_and_missing_folders() {
        let root = temp_dir("errors");
        let root_text = root.to_str().unwrap();
        assert!(file_create(root_text, "../escape.txt", None).is_err());
        assert!(file_create(root_text, "a/b.txt", None).is_err());
        assert!(file_create(root_text, "", None).is_err());
        assert!(file_create(&root.join("missing").to_string_lossy(), "x", None).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn random_paths_and_invalid_names_never_panic() {
        let root = temp_dir("fuzz");
        let root_text = root.to_str().unwrap();
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let alphabet = [
            '/', '\\', '\0', '.', 'a', ' ', '~', ':', '*', '?', '"', '\n', 'é',
        ];
        for _ in 0..500 {
            let mut text = String::new();
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let len = (state % 24) as usize;
            for _ in 0..len {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                text.push(alphabet[(state as usize) % alphabet.len()]);
            }
            let _ = resolve(&text);
            let _ = resolve(&format!("~/{text}"));
            let _ = resolve(&format!("~{text}"));
            let invalid = format!("/{text}\0");
            assert!(file_create(root_text, &invalid, None).is_err());
            assert!(file_trash(root_text, &invalid).is_err());
            let _ = dir_list(root_text);
            let _ = file_read(&root.join("absent").to_string_lossy());
            let _ = file_write(&root.join("target").to_string_lossy(), &text);
        }
        fs::remove_dir_all(&root).ok();
    }
}
