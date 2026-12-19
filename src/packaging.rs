use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::host::Host;

pub const EMBED_MAGIC: &[u8; 16] = b"TURTLYEMBED0001\n";
pub const MIME_TYPE: &str = "application/x-turtly";
pub const MIME_ICON: &str = "application-x-turtly";
pub const BUNDLED_APP_ICON: &[u8] = include_bytes!("../assets/app-icon.png");
pub const BUNDLED_APP_ICONS: &[(&str, &[u8])] = &[
    ("16x16", include_bytes!("../assets/app-icon-16.png")),
    ("24x24", include_bytes!("../assets/app-icon-24.png")),
    ("32x32", include_bytes!("../assets/app-icon-32.png")),
    ("48x48", include_bytes!("../assets/app-icon-48.png")),
    ("64x64", include_bytes!("../assets/app-icon-64.png")),
    ("128x128", include_bytes!("../assets/app-icon-128.png")),
    ("256x256", include_bytes!("../assets/app-icon-256.png")),
];
pub const BUNDLED_FILE_ICON: &[u8] = include_bytes!("../assets/file-icon.png");
pub const BUNDLED_FILE_ICON_ICO: &[u8] = include_bytes!("../assets/file-icon.ico");
pub const APPIMAGE_RUNTIME: &[u8] = include_bytes!("../packaging/appimage/runtime-x86_64");
const TRAILER_LEN: u64 = 16 + 4 + 8 + 4;
const FLAG_CONSOLE: u32 = 1 << 0;
const FLAG_INPUT: u32 = 1 << 1;
const FLAG_FILESYSTEM: u32 = 1 << 2;
const MACHO_MAGIC_64: u32 = 0xfeed_facf;
const MACHO_LC_SEGMENT_64: u32 = 0x19;
const MACHO_LC_SYMTAB: u32 = 0x2;
const MACHO_LC_SYMSEG: u32 = 0x3;
const MACHO_LC_DYSYMTAB: u32 = 0xb;
const MACHO_LC_TWOLEVEL_HINTS: u32 = 0x16;
const MACHO_LC_CODE_SIGNATURE: u32 = 0x1d;
const MACHO_LC_SEGMENT_SPLIT_INFO: u32 = 0x1e;
const MACHO_LC_ENCRYPTION_INFO: u32 = 0x21;
const MACHO_LC_DYLD_INFO: u32 = 0x22;
const MACHO_LC_DYLD_INFO_ONLY: u32 = 0x8000_0022;
const MACHO_LC_FUNCTION_STARTS: u32 = 0x26;
const MACHO_LC_MAIN: u32 = 0x8000_0028;
const MACHO_LC_DATA_IN_CODE: u32 = 0x29;
const MACHO_LC_DYLIB_CODE_SIGN_DRS: u32 = 0x2b;
const MACHO_LC_ENCRYPTION_INFO_64: u32 = 0x2c;
const MACHO_LC_LINKER_OPTIMIZATION_HINT: u32 = 0x2e;
const MACHO_LC_NOTE: u32 = 0x31;
const MACHO_LC_DYLD_EXPORTS_TRIE: u32 = 0x8000_0033;
const MACHO_LC_DYLD_CHAINED_FIXUPS: u32 = 0x8000_0034;
const MACHO_LC_FILESET_ENTRY: u32 = 0x8000_0035;
const MACHO_SEGMENT_COMMAND_SIZE: usize = 72;
const MACHO_SECTION_SIZE: usize = 80;
const MACHO_NEW_COMMAND_SIZE: usize = MACHO_SEGMENT_COMMAND_SIZE + MACHO_SECTION_SIZE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permissions {
    pub console: bool,
    pub input: bool,
    pub filesystem: bool,
}

impl Default for Permissions {
    fn default() -> Self {
        Self {
            console: true,
            input: true,
            filesystem: false,
        }
    }
}

impl Permissions {
    fn flags(self) -> u32 {
        let mut flags = 0;
        if self.console {
            flags |= FLAG_CONSOLE;
        }
        if self.input {
            flags |= FLAG_INPUT;
        }
        if self.filesystem {
            flags |= FLAG_FILESYSTEM;
        }
        flags
    }

    fn from_flags(flags: u32) -> Self {
        Self {
            console: flags & FLAG_CONSOLE != 0,
            input: flags & FLAG_INPUT != 0,
            filesystem: flags & FLAG_FILESYSTEM != 0,
        }
    }

    pub fn names(self) -> Vec<&'static str> {
        let mut names = Vec::new();
        if self.console {
            names.push("console");
        }
        if self.input {
            names.push("input");
        }
        if self.filesystem {
            names.push("filesystem");
        }
        names
    }
}

#[derive(Debug, Clone)]
pub struct AppInfo {
    pub name: String,

    pub id: String,
    pub version: String,

    pub entry: String,
    pub permissions: Permissions,
}

#[derive(Debug, Clone)]
pub struct AppPayload {
    pub info: AppInfo,
    pub source: String,
}

#[derive(Debug, Default, Clone)]
pub struct Manifest {
    pub name: Option<String>,
    pub id: Option<String>,
    pub version: Option<String>,
    pub entry: Option<String>,
    pub permissions: Option<Vec<String>>,
}

impl Manifest {
    pub fn near(entry: &Path) -> Result<Self, String> {
        let Some(parent) = entry.parent() else {
            return Ok(Self::default());
        };
        let path = parent.join("turtly.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("I couldn't read `{}`: {e}", path.display()))?;
        Self::parse(&text, &path)
    }

    pub fn parse(text: &str, path: &Path) -> Result<Self, String> {
        let mut manifest = Self::default();
        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!(
                    "`{}` line {} should look like `name = \"My app\"`.",
                    path.display(),
                    index + 1
                ));
            };
            let key = key.trim();
            let value = value.trim();
            match key {
                "name" => manifest.name = Some(parse_string(value, path, index)?),
                "id" => manifest.id = Some(parse_string(value, path, index)?),
                "version" => manifest.version = Some(parse_string(value, path, index)?),
                "entry" => manifest.entry = Some(parse_string(value, path, index)?),
                "permissions" => manifest.permissions = Some(parse_array(value, path, index)?),

                _ => {}
            }
        }
        Ok(manifest)
    }
}

fn parse_string(value: &str, path: &Path, line: usize) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        return Ok(trimmed[1..trimmed.len() - 1].replace("\\\"", "\""));
    }
    if trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2 {
        return Ok(trimmed[1..trimmed.len() - 1].to_string());
    }
    Err(format!(
        "`{}` line {} needs text in quotes, like `name = \"My app\"`.",
        path.display(),
        line + 1
    ))
}

fn parse_array(value: &str, path: &Path, line: usize) -> Result<Vec<String>, String> {
    let trimmed = value.trim();
    let Some(inner) = trimmed.strip_prefix('[').and_then(|v| v.strip_suffix(']')) else {
        return Err(format!(
            "`{}` line {} needs a list, like `permissions = [\"console\", \"input\"]`.",
            path.display(),
            line + 1
        ));
    };
    let mut items = Vec::new();
    for part in inner.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        items.push(parse_string(part, path, line)?);
    }
    Ok(items)
}

pub fn app_info(
    entry: &Path,
    manifest: &Manifest,
    name_override: Option<&str>,
    version_override: Option<&str>,
    denied_input: bool,
) -> Result<AppInfo, String> {
    let stem = entry
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("turtly-app");
    let fallback_name = pretty_name(stem);
    let name = name_override
        .map(str::to_string)
        .or_else(|| manifest.name.clone())
        .unwrap_or(fallback_name);
    let id = manifest
        .id
        .as_deref()
        .map(sanitize_id)
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| sanitize_id(stem));
    let id = if id.is_empty() {
        "turtly-app".to_string()
    } else {
        id
    };
    let version = version_override
        .map(str::to_string)
        .or_else(|| manifest.version.clone())
        .unwrap_or_else(|| "0.1.0".to_string());
    let mut permissions = Permissions::default();
    if let Some(list) = &manifest.permissions {
        let mut allowed = Permissions {
            console: false,
            input: false,
            filesystem: false,
        };
        for permission in list {
            match permission.as_str() {
                "console" => allowed.console = true,
                "input" => allowed.input = true,
                "filesystem" => allowed.filesystem = true,
                other => {
                    return Err(format!(
                        "There isn't a permission called `{other}` yet. Use `console`, `input`, or `filesystem`."
                    ))
                }
            }
        }
        permissions = allowed;
    }
    if denied_input {
        permissions.input = false;
    }

    permissions.console = true;
    Ok(AppInfo {
        name,
        id,
        version,
        entry: entry
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("main.trtl")
            .to_string(),
        permissions,
    })
}

pub fn pretty_name(stem: &str) -> String {
    let mut words = Vec::new();
    for word in stem.split(['-', '_']) {
        if word.is_empty() {
            continue;
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            words.push(format!("{}{}", first.to_uppercase(), chars.as_str()));
        }
    }
    if words.is_empty() {
        "Turtly App".to_string()
    } else {
        words.join(" ")
    }
}

pub fn sanitize_id(text: &str) -> String {
    let mut id = String::new();
    let mut dash = false;
    for ch in text.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            id.push(ch);
            dash = false;
        } else if !dash && !id.is_empty() {
            id.push('-');
            dash = true;
        }
    }
    while id.ends_with('-') {
        id.pop();
    }
    id.truncate(48);
    while id.ends_with('-') {
        id.pop();
    }
    id
}

pub fn encode_payload(info: &AppInfo, source: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(source.len() + 96);
    put_text(&mut out, &info.name);
    put_text(&mut out, &info.id);
    put_text(&mut out, &info.version);
    put_text(&mut out, &info.entry);
    out.extend_from_slice(&info.permissions.flags().to_le_bytes());
    put_text(&mut out, source);
    out
}

pub fn decode_payload(bytes: &[u8]) -> Result<AppPayload, String> {
    let mut pos = 0usize;
    let name = get_text(bytes, &mut pos, "app name")?;
    let id = get_text(bytes, &mut pos, "app id")?;
    let version = get_text(bytes, &mut pos, "version")?;
    let entry = get_text(bytes, &mut pos, "entry file")?;
    let flags = get_u32(bytes, &mut pos, "permission flags")?;
    let source = get_text(bytes, &mut pos, "program source")?;
    Ok(AppPayload {
        info: AppInfo {
            name,
            id,
            version,
            entry,
            permissions: Permissions::from_flags(flags),
        },
        source,
    })
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

fn get_u32(bytes: &[u8], pos: &mut usize, what: &str) -> Result<u32, String> {
    let end = pos
        .checked_add(4)
        .ok_or_else(|| "The embedded app header is too large.".to_string())?;
    let slice = bytes
        .get(*pos..end)
        .ok_or_else(|| format!("The embedded app is missing its {what}."))?;
    *pos = end;
    let array: [u8; 4] = slice
        .try_into()
        .map_err(|_| format!("The embedded app has a bad {what}."))?;
    Ok(u32::from_le_bytes(array))
}

fn get_text(bytes: &[u8], pos: &mut usize, what: &str) -> Result<String, String> {
    let len = get_u32(bytes, pos, what)? as usize;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| format!("The embedded app has a bad {what} length."))?;
    let slice = bytes
        .get(*pos..end)
        .ok_or_else(|| format!("The embedded app is missing its {what}."))?;
    *pos = end;
    String::from_utf8(slice.to_vec())
        .map_err(|_| format!("The embedded app has a {what} that isn't valid UTF-8."))
}

#[cfg(not(target_os = "macos"))]
fn append_payload_bytes(data: &mut Vec<u8>, payload: &[u8]) {
    let len = payload.len() as u64;
    let crc = crc32(payload);
    data.extend_from_slice(payload);
    data.extend_from_slice(&len.to_le_bytes());
    data.extend_from_slice(&crc.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(EMBED_MAGIC);
}

fn strip_payload(data: &mut Vec<u8>) {
    if let Some((payload_len, _)) = trailer_of(data) {
        let keep = data.len() as u64 - TRAILER_LEN - payload_len;
        data.truncate(keep as usize);
    }
}

fn trailer_of(data: &[u8]) -> Option<(u64, u32)> {
    if (data.len() as u64) < TRAILER_LEN {
        return None;
    }
    let end = data.len();
    let magic_start = end - 16;
    if &data[magic_start..end] != EMBED_MAGIC {
        return None;
    }
    let len_start = end - 16 - 4 - 8;
    let payload_len = u64::from_le_bytes(data[len_start..len_start + 8].try_into().ok()?);
    let crc = u32::from_le_bytes(data[len_start + 8..len_start + 12].try_into().ok()?);
    if payload_len > (len_start as u64) {
        return None;
    }
    Some((payload_len, crc))
}

struct MachSegment {
    cmd_offset: usize,
    segname: [u8; 16],
    vmaddr: u64,
    vmsize: u64,
    fileoff: u64,
    filesize: u64,
}

struct MachO {
    ncmds: u32,
    sizeofcmds: u32,
    header_end: usize,
    first_section_offset: usize,
    segments: Vec<MachSegment>,
    payload: Option<(usize, usize)>,
    #[allow(dead_code)]
    has_signature: bool,
}

fn macho_name16(text: &str) -> [u8; 16] {
    let mut name = [0u8; 16];
    let bytes = text.as_bytes();
    let len = bytes.len().min(16);
    name[..len].copy_from_slice(&bytes[..len]);
    name
}

fn macho_name_is(name: &[u8], text: &str) -> bool {
    let bytes = text.as_bytes();
    name.len() == 16
        && name.get(..bytes.len()) == Some(bytes)
        && name[bytes.len()..].iter().all(|byte| *byte == 0)
}

fn macho_u32(data: &[u8], at: usize) -> Result<u32, String> {
    let end = at
        .checked_add(4)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    let slice = data
        .get(at..end)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    let array: [u8; 4] = slice
        .try_into()
        .map_err(|_| "The macOS runtime is malformed.".to_string())?;
    Ok(u32::from_le_bytes(array))
}

fn macho_u64(data: &[u8], at: usize) -> Result<u64, String> {
    let end = at
        .checked_add(8)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    let slice = data
        .get(at..end)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    let array: [u8; 8] = slice
        .try_into()
        .map_err(|_| "The macOS runtime is malformed.".to_string())?;
    Ok(u64::from_le_bytes(array))
}

fn macho_put_u32(data: &mut [u8], at: usize, value: u32) -> Result<(), String> {
    let end = at
        .checked_add(4)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    let slice = data
        .get_mut(at..end)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    slice.copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn macho_put_u64(data: &mut [u8], at: usize, value: u64) -> Result<(), String> {
    let end = at
        .checked_add(8)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    let slice = data
        .get_mut(at..end)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    slice.copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn parse_macho(data: &[u8]) -> Result<MachO, String> {
    if data.len() < 32 {
        return Err("The macOS runtime is too small.".to_string());
    }
    if macho_u32(data, 0)? != MACHO_MAGIC_64 {
        return Err("The macOS runtime is not a 64-bit Mach-O executable.".to_string());
    }
    let ncmds = macho_u32(data, 16)?;
    let sizeofcmds = macho_u32(data, 20)?;
    let header_end = 32usize
        .checked_add(sizeofcmds as usize)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    if header_end > data.len() {
        return Err("The macOS runtime is truncated.".to_string());
    }
    let mut segments = Vec::new();
    let mut payload = None;
    let mut first_section_offset = usize::MAX;
    let mut has_signature = false;
    let mut pos = 32usize;
    for _ in 0..ncmds {
        if pos.checked_add(8).is_none_or(|end| end > header_end) {
            return Err("The macOS runtime has a malformed load command.".to_string());
        }
        let cmd = macho_u32(data, pos)?;
        let cmdsize = macho_u32(data, pos + 4)? as usize;
        if cmdsize < 8 {
            return Err("The macOS runtime has a malformed load command.".to_string());
        }
        let end = pos
            .checked_add(cmdsize)
            .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
        if end > header_end {
            return Err("The macOS runtime has a malformed load command.".to_string());
        }
        if cmd == MACHO_LC_CODE_SIGNATURE {
            has_signature = true;
        }
        if cmd == MACHO_LC_SEGMENT_64 {
            if cmdsize < MACHO_SEGMENT_COMMAND_SIZE {
                return Err("The macOS runtime has a malformed segment.".to_string());
            }
            let mut segname = [0u8; 16];
            segname.copy_from_slice(
                data.get(pos + 8..pos + 24)
                    .ok_or_else(|| "The macOS runtime is malformed.".to_string())?,
            );
            let vmaddr = macho_u64(data, pos + 24)?;
            let vmsize = macho_u64(data, pos + 32)?;
            let fileoff = macho_u64(data, pos + 40)?;
            let filesize = macho_u64(data, pos + 48)?;
            let nsects = macho_u32(data, pos + 64)? as usize;
            let sections_end = MACHO_SEGMENT_COMMAND_SIZE
                .checked_add(
                    nsects
                        .checked_mul(MACHO_SECTION_SIZE)
                        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?,
                )
                .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
            if sections_end > cmdsize {
                return Err("The macOS runtime has a malformed segment.".to_string());
            }
            for index in 0..nsects {
                let section = pos + MACHO_SEGMENT_COMMAND_SIZE + index * MACHO_SECTION_SIZE;
                let offset = macho_u32(data, section + 48)? as usize;
                let size = macho_u64(data, section + 40)?;
                if offset > 0 && offset < first_section_offset {
                    first_section_offset = offset;
                }
                let mut sectname = [0u8; 16];
                sectname.copy_from_slice(
                    data.get(section..section + 16)
                        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?,
                );
                if macho_name_is(&segname, "__TURTLY") && macho_name_is(&sectname, "__payload") {
                    let size = usize::try_from(size)
                        .map_err(|_| "The macOS runtime payload is too large.".to_string())?;
                    payload = Some((offset, size));
                }
            }
            segments.push(MachSegment {
                cmd_offset: pos,
                segname,
                vmaddr,
                vmsize,
                fileoff,
                filesize,
            });
        }
        pos = end;
    }
    Ok(MachO {
        ncmds,
        sizeofcmds,
        header_end,
        first_section_offset,
        segments,
        payload,
        has_signature,
    })
}

fn macho_payload_range(data: &[u8]) -> Option<(usize, usize)> {
    parse_macho(data).ok()?.payload
}

fn macho_page_size(data: &[u8]) -> usize {
    match macho_u32(data, 4) {
        Ok(0x0100_000c) => 0x4000,
        _ => 0x1000,
    }
}

fn align_up(value: usize, alignment: usize) -> Result<usize, String> {
    if alignment == 0 {
        return Err("The macOS runtime has an invalid alignment.".to_string());
    }
    value
        .checked_add(alignment - 1)
        .map(|value| value / alignment * alignment)
        .ok_or_else(|| "The embedded app is too large for this computer.".to_string())
}

#[allow(dead_code)]
fn macho_segment_size(payload_len: usize, page: usize) -> Result<usize, String> {
    let aligned = align_up(payload_len.max(1), page)?;
    Ok(aligned.max(0x4000))
}

#[allow(dead_code)]
fn write_new_macho_segment(
    data: &mut [u8],
    at: usize,
    vmaddr: u64,
    size: usize,
    fileoff: usize,
    payload_len: usize,
) -> Result<(), String> {
    let fileoff = u32::try_from(fileoff)
        .map_err(|_| "The macOS runtime is too large for an embedded app.".to_string())?;
    macho_put_u32(data, at, MACHO_LC_SEGMENT_64)?;
    macho_put_u32(data, at + 4, MACHO_NEW_COMMAND_SIZE as u32)?;
    data.get_mut(at + 8..at + 24)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?
        .copy_from_slice(&macho_name16("__TURTLY"));
    macho_put_u64(data, at + 24, vmaddr)?;
    macho_put_u64(data, at + 32, size as u64)?;
    macho_put_u64(data, at + 40, fileoff as u64)?;
    macho_put_u64(data, at + 48, size as u64)?;
    macho_put_u32(data, at + 56, 1)?;
    macho_put_u32(data, at + 60, 1)?;
    macho_put_u32(data, at + 64, 1)?;
    macho_put_u32(data, at + 68, 0)?;
    let section = at + MACHO_SEGMENT_COMMAND_SIZE;
    data.get_mut(section..section + 16)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?
        .copy_from_slice(&macho_name16("__payload"));
    data.get_mut(section + 16..section + 32)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?
        .copy_from_slice(&macho_name16("__TURTLY"));
    macho_put_u64(data, section + 32, vmaddr)?;
    macho_put_u64(data, section + 40, payload_len as u64)?;
    macho_put_u32(data, section + 48, fileoff)?;
    macho_put_u32(data, section + 52, if payload_len < 16 { 0 } else { 4 })?;
    macho_put_u32(data, section + 56, 0)?;
    macho_put_u32(data, section + 60, 0)?;
    macho_put_u32(data, section + 64, 0)?;
    macho_put_u32(data, section + 68, 0)?;
    macho_put_u32(data, section + 72, 0)?;
    macho_put_u32(data, section + 76, 0)?;
    Ok(())
}

#[allow(dead_code)]
fn shift_macho_u32(
    data: &mut [u8],
    at: usize,
    insert: u64,
    end: u64,
    shift: u64,
) -> Result<(), String> {
    let value = macho_u32(data, at)? as u64;
    if value >= insert && value <= end {
        let value = value
            .checked_add(shift)
            .ok_or_else(|| "The macOS runtime is too large for an embedded app.".to_string())?;
        let value = u32::try_from(value)
            .map_err(|_| "The macOS runtime is too large for an embedded app.".to_string())?;
        macho_put_u32(data, at, value)?;
    }
    Ok(())
}

#[allow(dead_code)]
fn shift_macho_u64(
    data: &mut [u8],
    at: usize,
    insert: u64,
    end: u64,
    shift: u64,
) -> Result<(), String> {
    let value = macho_u64(data, at)?;
    if value >= insert && value <= end {
        let value = value
            .checked_add(shift)
            .ok_or_else(|| "The macOS runtime is too large for an embedded app.".to_string())?;
        macho_put_u64(data, at, value)?;
    }
    Ok(())
}

#[allow(dead_code)]
fn update_macho_offsets(
    data: &mut [u8],
    info: &MachO,
    insert: u64,
    end: u64,
    shift: u64,
) -> Result<(), String> {
    let mut pos = 32usize;
    for _ in 0..info.ncmds {
        let cmd = macho_u32(data, pos)?;
        let cmdsize = macho_u32(data, pos + 4)? as usize;
        match cmd {
            MACHO_LC_SEGMENT_64 => {}
            MACHO_LC_SYMTAB => {
                shift_macho_u32(data, pos + 8, insert, end, shift)?;
                shift_macho_u32(data, pos + 16, insert, end, shift)?;
            }
            MACHO_LC_SYMSEG => shift_macho_u32(data, pos + 8, insert, end, shift)?,
            MACHO_LC_DYSYMTAB => {
                for offset in [32, 40, 48, 56, 64, 72] {
                    shift_macho_u32(data, pos + offset, insert, end, shift)?;
                }
            }
            MACHO_LC_TWOLEVEL_HINTS => shift_macho_u32(data, pos + 8, insert, end, shift)?,
            MACHO_LC_CODE_SIGNATURE
            | MACHO_LC_SEGMENT_SPLIT_INFO
            | MACHO_LC_FUNCTION_STARTS
            | MACHO_LC_DATA_IN_CODE
            | MACHO_LC_DYLIB_CODE_SIGN_DRS
            | MACHO_LC_LINKER_OPTIMIZATION_HINT
            | MACHO_LC_DYLD_EXPORTS_TRIE
            | MACHO_LC_DYLD_CHAINED_FIXUPS => shift_macho_u32(data, pos + 8, insert, end, shift)?,
            MACHO_LC_ENCRYPTION_INFO | MACHO_LC_ENCRYPTION_INFO_64 => {
                shift_macho_u32(data, pos + 8, insert, end, shift)?;
            }
            MACHO_LC_DYLD_INFO | MACHO_LC_DYLD_INFO_ONLY => {
                for offset in [8, 16, 24, 32, 40] {
                    shift_macho_u32(data, pos + offset, insert, end, shift)?;
                }
            }
            MACHO_LC_MAIN => {}
            MACHO_LC_NOTE => shift_macho_u64(data, pos + 24, insert, end, shift)?,
            MACHO_LC_FILESET_ENTRY => shift_macho_u64(data, pos + 16, insert, end, shift)?,
            _ => {}
        }
        pos = pos
            .checked_add(cmdsize)
            .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    }
    Ok(())
}

#[allow(dead_code)]
fn inject_macho_payload(data: &mut Vec<u8>, payload: &[u8]) -> Result<(), String> {
    let info = parse_macho(data)?;
    if info.payload.is_some() {
        return Err("This Turtly binary already contains an exported app.".to_string());
    }
    let linkedit = info
        .segments
        .iter()
        .find(|segment| macho_name_is(&segment.segname, "__LINKEDIT"))
        .ok_or_else(|| "The macOS runtime has no __LINKEDIT segment.".to_string())?;
    let insert = usize::try_from(linkedit.fileoff)
        .map_err(|_| "The macOS runtime is too large for an embedded app.".to_string())?;
    if insert > data.len() || insert == 0 {
        return Err("The macOS runtime has a malformed __LINKEDIT segment.".to_string());
    }
    let command_at = linkedit.cmd_offset;
    let command_end = command_at
        .checked_add(MACHO_NEW_COMMAND_SIZE)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    let new_header_end = info
        .header_end
        .checked_add(MACHO_NEW_COMMAND_SIZE)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    if info.first_section_offset == usize::MAX || new_header_end > info.first_section_offset {
        return Err(
            "This macOS runtime has no room for an embedded app. Rebuild Turtly with extra header padding, then export again."
                .to_string(),
        );
    }
    if command_end > insert {
        return Err("The macOS runtime has a malformed header.".to_string());
    }
    for segment in &info.segments {
        if !std::ptr::eq(segment, linkedit) {
            let end = segment
                .fileoff
                .checked_add(segment.filesize)
                .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
            if end > insert as u64 {
                return Err("The macOS runtime has a malformed segment layout.".to_string());
            }
        }
    }
    let page = macho_page_size(data);
    let shift = macho_segment_size(payload.len(), page)?;
    let old_linkedit_vmaddr = linkedit.vmaddr;
    let old_linkedit_fileoff = linkedit.fileoff;
    let old_linkedit_filesize = linkedit.filesize;
    let old_linkedit_vmsize = linkedit.vmsize;
    let new_linkedit_vmaddr = old_linkedit_vmaddr
        .checked_add(shift as u64)
        .ok_or_else(|| "The macOS runtime is too large for an embedded app.".to_string())?;
    let new_linkedit_fileoff = old_linkedit_fileoff
        .checked_add(shift as u64)
        .ok_or_else(|| "The macOS runtime is too large for an embedded app.".to_string())?;
    let mut out = Vec::with_capacity(
        data.len()
            .checked_add(shift)
            .ok_or_else(|| "The embedded app is too large for this computer.".to_string())?,
    );
    out.extend_from_slice(&data[..insert]);
    out.extend_from_slice(payload);
    out.resize(insert + shift, 0);
    out.extend_from_slice(&data[insert..]);
    macho_put_u32(
        &mut out,
        16,
        info.ncmds
            .checked_add(1)
            .ok_or_else(|| "The macOS runtime is malformed.".to_string())?,
    )?;
    macho_put_u32(
        &mut out,
        20,
        info.sizeofcmds
            .checked_add(MACHO_NEW_COMMAND_SIZE as u32)
            .ok_or_else(|| "The macOS runtime is malformed.".to_string())?,
    )?;
    macho_put_u64(&mut out, command_at + 24, new_linkedit_vmaddr)?;
    macho_put_u64(&mut out, command_at + 32, old_linkedit_vmsize)?;
    macho_put_u64(&mut out, command_at + 40, new_linkedit_fileoff)?;
    macho_put_u64(&mut out, command_at + 48, old_linkedit_filesize)?;
    for segment in &info.segments {
        if !std::ptr::eq(segment, linkedit) && segment.fileoff >= old_linkedit_fileoff {
            macho_put_u64(
                &mut out,
                segment.cmd_offset + 40,
                segment.fileoff.checked_add(shift as u64).ok_or_else(|| {
                    "The macOS runtime is too large for an embedded app.".to_string()
                })?,
            )?;
            if segment.vmaddr >= old_linkedit_vmaddr {
                macho_put_u64(
                    &mut out,
                    segment.cmd_offset + 24,
                    segment.vmaddr.checked_add(shift as u64).ok_or_else(|| {
                        "The macOS runtime is too large for an embedded app.".to_string()
                    })?,
                )?;
            }
        }
    }
    let range_end = old_linkedit_fileoff
        .checked_add(old_linkedit_filesize)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    update_macho_offsets(
        &mut out,
        &info,
        old_linkedit_fileoff,
        range_end,
        shift as u64,
    )?;
    out.copy_within(
        command_at..info.header_end,
        command_at + MACHO_NEW_COMMAND_SIZE,
    );
    write_new_macho_segment(
        &mut out,
        command_at,
        old_linkedit_vmaddr,
        shift,
        insert,
        payload.len(),
    )?;
    *data = out;
    Ok(())
}

#[cfg(target_os = "macos")]
fn strip_macho_signature(data: &[u8]) -> Result<Vec<u8>, String> {
    if !parse_macho(data)?.has_signature {
        return Ok(data.to_vec());
    }
    let dir = unique_temp_dir("strip")?;
    let path = dir.join("turtly-runtime");
    let result = (|| {
        fs::write(&path, data).map_err(|e| format!("I couldn't prepare the runtime: {e}"))?;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("I couldn't prepare the runtime: {e}"))?;
        let output = Command::new("codesign")
            .arg("--remove-signature")
            .arg(&path)
            .output()
            .map_err(|e| format!("I couldn't run `codesign`: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "`codesign` couldn't prepare the runtime: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        fs::read(&path).map_err(|e| format!("I couldn't read the runtime: {e}"))
    })();
    fs::remove_dir_all(&dir).ok();
    result
}

#[cfg(target_os = "macos")]
fn sign_macho_bytes(data: &[u8], identity: &str) -> Result<Vec<u8>, String> {
    let dir = unique_temp_dir("sign")?;
    let path = dir.join("turtly-runtime");
    let result = (|| {
        fs::write(&path, data)
            .map_err(|e| format!("I couldn't prepare the runtime for signing: {e}"))?;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("I couldn't prepare the runtime for signing: {e}"))?;
        let output = Command::new("codesign")
            .args(["--force", "--sign", identity])
            .arg(&path)
            .output()
            .map_err(|e| {
                format!(
                    "I couldn't run `codesign` to sign the app: {e}. Install the macOS command line tools or export without signing."
                )
            })?;
        if !output.status.success() {
            return Err(format!(
                "`codesign` couldn't sign the app: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        fs::read(&path).map_err(|e| format!("I couldn't read the signed app: {e}"))
    })();
    fs::remove_dir_all(&dir).ok();
    result
}

#[cfg(target_os = "macos")]
fn macos_app_binary(data: Vec<u8>, payload: &[u8], identity: &str) -> Result<Vec<u8>, String> {
    let stripped = strip_macho_signature(&data)?;
    let mut injected = stripped;
    inject_macho_payload(&mut injected, payload)?;
    sign_macho_bytes(&injected, identity)
}

fn read_macho_payload(file: &mut File, size: u64) -> Result<Option<Vec<u8>>, String> {
    if size < 32 {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut header = [0u8; 32];
    file.read_exact(&mut header)
        .map_err(|e| format!("I couldn't read the app header: {e}"))?;
    if macho_u32(&header, 0)? != MACHO_MAGIC_64 {
        return Ok(None);
    }
    let sizeofcmds = macho_u32(&header, 20)?;
    let commands_len = 32usize
        .checked_add(sizeofcmds as usize)
        .ok_or_else(|| "The macOS runtime is malformed.".to_string())?;
    if commands_len > 1024 * 1024 || commands_len as u64 > size {
        return Ok(None);
    }
    let mut commands = vec![0u8; commands_len];
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    file.read_exact(&mut commands)
        .map_err(|e| format!("I couldn't read the app commands: {e}"))?;
    let Some((offset, length)) = macho_payload_range(&commands) else {
        return Ok(None);
    };
    let end = (offset as u64)
        .checked_add(length as u64)
        .ok_or_else(|| "The embedded app is damaged.".to_string())?;
    if end > size {
        return Err("The embedded app is truncated or damaged.".to_string());
    }
    file.seek(SeekFrom::Start(offset as u64))
        .map_err(|e| e.to_string())?;
    let mut payload = vec![0u8; length];
    file.read_exact(&mut payload)
        .map_err(|e| format!("I couldn't read the embedded app: {e}"))?;
    Ok(Some(payload))
}

pub fn read_embedded_payload(exe: &Path) -> Result<Option<Vec<u8>>, String> {
    let mut file =
        File::open(exe).map_err(|e| format!("I couldn't open `{}`: {e}", exe.display()))?;
    let size = file
        .metadata()
        .map_err(|e| format!("I couldn't inspect `{}`: {e}", exe.display()))?
        .len();
    if let Some(payload) = read_macho_payload(&mut file, size)? {
        return Ok(Some(payload));
    }
    if size < TRAILER_LEN {
        return Ok(None);
    }
    file.seek(SeekFrom::End(-(TRAILER_LEN as i64)))
        .map_err(|e| e.to_string())?;
    let mut trailer = [0u8; TRAILER_LEN as usize];
    file.read_exact(&mut trailer)
        .map_err(|e| format!("I couldn't read `{}`: {e}", exe.display()))?;

    if &trailer[16..32] != EMBED_MAGIC {
        return Ok(None);
    }
    let payload_len = u64::from_le_bytes(trailer[0..8].try_into().map_err(|_| "bad trailer")?);
    let expected_crc = u32::from_le_bytes(trailer[8..12].try_into().map_err(|_| "bad checksum")?);
    if payload_len > size.saturating_sub(TRAILER_LEN) {
        return Err("The embedded app is truncated or damaged.".to_string());
    }
    let payload_len = usize::try_from(payload_len)
        .map_err(|_| "The embedded app is too large for this computer.".to_string())?;
    let start = size - TRAILER_LEN - payload_len as u64;
    file.seek(SeekFrom::Start(start))
        .map_err(|e| e.to_string())?;
    let mut payload = vec![0u8; payload_len];
    file.read_exact(&mut payload)
        .map_err(|e| format!("I couldn't read the embedded app: {e}"))?;
    if crc32(&payload) != expected_crc {
        return Err("The embedded app is damaged (checksum mismatch).".to_string());
    }
    Ok(Some(payload))
}

pub fn read_embedded_app(exe: &Path) -> Result<Option<AppPayload>, String> {
    match read_embedded_payload(exe)? {
        Some(bytes) => decode_payload(&bytes).map(Some),
        None => Ok(None),
    }
}

fn runtime_bytes(runtime: &Path) -> Result<Vec<u8>, String> {
    let mut data =
        fs::read(runtime).map_err(|e| format!("I couldn't read the Turtly runtime: {e}"))?;
    strip_payload(&mut data);
    Ok(data)
}

fn app_binary_signed(
    runtime: &Path,
    payload: &[u8],
    sign: Option<&str>,
) -> Result<Vec<u8>, String> {
    let data = runtime_bytes(runtime)?;
    #[cfg(target_os = "macos")]
    {
        macos_app_binary(data, payload, sign.unwrap_or("-"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = sign;
        let mut data = data;
        append_payload_bytes(&mut data, payload);
        Ok(data)
    }
}

pub fn app_binary(runtime: &Path, payload: &[u8]) -> Result<Vec<u8>, String> {
    app_binary_signed(runtime, payload, None)
}

fn write_app(out: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("I couldn't create `{}`: {e}", parent.display()))?;
        }
    }
    fs::write(out, data).map_err(|e| format!("I couldn't write `{}`: {e}", out.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(out, fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

pub fn export_app(runtime: &Path, out: &Path, payload: &[u8]) -> Result<(), String> {
    let data = app_binary(runtime, payload)?;
    write_app(out, &data)
}

pub fn export_app_signed(
    runtime: &Path,
    out: &Path,
    payload: &[u8],
    sign: Option<&str>,
) -> Result<(), String> {
    if sign.is_some() && !cfg!(target_os = "macos") {
        return Err(
            "The `--sign` option is only available when exporting on macOS. Export without it on this computer."
                .to_string(),
        );
    }
    let data = app_binary_signed(runtime, payload, sign)?;
    write_app(out, &data)
}

pub fn executable_name(id: &str) -> String {
    format!("{id}{}", std::env::consts::EXE_SUFFIX)
}

pub struct PermissionHost<'a> {
    inner: &'a mut dyn Host,
    allow_input: bool,
    allow_filesystem: bool,
}

impl<'a> PermissionHost<'a> {
    pub fn new(inner: &'a mut dyn Host, permissions: Permissions) -> Self {
        Self {
            inner,
            allow_input: permissions.input,
            allow_filesystem: permissions.filesystem,
        }
    }

    fn check_filesystem(&self) -> Result<(), String> {
        if self.allow_filesystem {
            Ok(())
        } else {
            Err("this exported app wasn't given permission to use files. Ask whoever packaged it to allow `filesystem`.".to_string())
        }
    }
}

impl Host for PermissionHost<'_> {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.inner.write(text)
    }

    fn read_line(&mut self, prompt: &str) -> Result<Option<String>, String> {
        if !self.allow_input {
            return Err(
                "this exported app wasn't given permission to read input. Ask whoever packaged it to allow `input`."
                    .to_string(),
            );
        }
        self.inner.read_line(prompt)
    }

    fn write_stderr(&mut self, text: &str) -> Result<(), String> {
        self.inner.write_stderr(text)
    }

    fn file_create(
        &mut self,
        directory: &str,
        name: &str,
        contents: Option<&str>,
    ) -> Result<(), String> {
        self.check_filesystem()?;
        self.inner.file_create(directory, name, contents)
    }

    fn file_trash(&mut self, directory: &str, name: &str) -> Result<(), String> {
        self.check_filesystem()?;
        self.inner.file_trash(directory, name)
    }

    fn dir_list(&mut self, directory: &str) -> Result<Vec<String>, String> {
        self.check_filesystem()?;
        self.inner.dir_list(directory)
    }

    fn file_read(&mut self, file: &str) -> Result<String, String> {
        self.check_filesystem()?;
        self.inner.file_read(file)
    }

    fn file_write(&mut self, file: &str, contents: &str) -> Result<(), String> {
        self.check_filesystem()?;
        self.inner.file_write(file, contents)
    }
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

pub struct ZipBuilder {
    entries: Vec<ZipEntry>,
}

struct ZipEntry {
    name: String,
    data: Vec<u8>,
    mode: u32,
}

impl ZipBuilder {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn add(&mut self, name: impl Into<String>, data: impl Into<Vec<u8>>, mode: u32) {
        self.entries.push(ZipEntry {
            name: name.into(),
            data: data.into(),
            mode,
        });
    }

    pub fn add_text(&mut self, name: impl Into<String>, text: impl Into<String>) {
        self.add(name, text.into().into_bytes(), 0o644);
    }

    pub fn finish(self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for entry in &self.entries {
            let name = entry.name.as_bytes();
            let offset = out.len() as u32;
            let crc = crc32(&entry.data);
            let size = entry.data.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0x0800u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0x0021u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name);
            out.extend_from_slice(&entry.data);

            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&0x031Eu16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0x0800u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0x0021u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&(entry.mode << 16).to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name);
        }
        let central_offset = out.len() as u32;
        let central_size = central.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&central_size.to_le_bytes());
        out.extend_from_slice(&central_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
}

impl Default for ZipBuilder {
    fn default() -> Self {
        Self::new()
    }
}

fn tar_append_file(tar: &mut Vec<u8>, name: &str, data: &[u8], mode: u32) {
    tar.extend_from_slice(&tar_header(name, data.len(), mode, b'0'));
    tar.extend_from_slice(data);
    let pad = (512 - data.len() % 512) % 512;
    tar.extend(std::iter::repeat_n(0u8, pad));
}

fn tar_header(name: &str, size: usize, mode: u32, kind: u8) -> [u8; 512] {
    let mut header = [0u8; 512];
    let name_bytes = name.as_bytes();
    let name_len = name_bytes.len().min(100);
    header[..name_len].copy_from_slice(&name_bytes[..name_len]);
    write_octal(&mut header[100..108], mode as u64);
    write_octal(&mut header[108..116], 0);
    write_octal(&mut header[116..124], 0);
    write_octal(&mut header[124..136], size as u64);
    write_octal(&mut header[136..148], 0);
    header[148..156].fill(b' ');
    header[156] = kind;
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let checksum: u64 = header.iter().map(|&byte| byte as u64).sum();
    write_checksum(&mut header[148..156], checksum);
    header
}

fn write_octal(field: &mut [u8], value: u64) {
    let width = field.len() - 1;
    let text = format!("{value:0width$o}");
    let text = if text.len() > width {
        &text[text.len() - width..]
    } else {
        &text
    };
    field[..width].fill(b'0');
    let start = width - text.len();
    field[start..width].copy_from_slice(text.as_bytes());
    field[width] = 0;
}

fn write_checksum(field: &mut [u8], value: u64) {
    let text = format!("{value:06o}");
    let text = if text.len() > 6 {
        &text[text.len() - 6..]
    } else {
        &text
    };
    field.fill(b' ');
    field[..text.len()].copy_from_slice(text.as_bytes());
    field[6] = 0;
    field[7] = b' ';
}

fn tar_finish(mut tar: Vec<u8>) -> Vec<u8> {
    tar.extend(std::iter::repeat_n(0u8, 1024));
    tar
}

fn ar_member(out: &mut Vec<u8>, name: &str, data: &[u8]) {
    let mut header = [b' '; 60];
    let name_bytes = name.as_bytes();
    let name_len = name_bytes.len().min(16);
    header[..name_len].copy_from_slice(&name_bytes[..name_len]);
    let mtime = format!("{:<12}", 0);
    header[16..28].copy_from_slice(mtime.as_bytes());
    header[28..34].copy_from_slice(b"0     ");
    header[34..40].copy_from_slice(b"0     ");
    header[40..48].copy_from_slice(b"100644  ");
    let size = format!("{:<10}", data.len());
    header[48..58].copy_from_slice(size.as_bytes());
    header[58..60].copy_from_slice(b"`\n");
    out.extend_from_slice(&header);
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(b'\n');
    }
}

fn debian_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "i386",
        "arm" => "armhf",
        other => other,
    }
}

fn control_text(info: &AppInfo, installed_kb: u64) -> String {
    format!(
        "Package: {id}\n\
         Version: {version}\n\
         Architecture: {arch}\n\
         Maintainer: Turtly <turtly@example.invalid>\n\
         Installed-Size: {kb}\n\
         Section: utils\n\
         Priority: optional\n\
         Description: {name}\n\
         \x20 A friendly Turtly program packaged as a desktop app.\n",
        id = info.id,
        version = info.version,
        arch = debian_arch(),
        kb = installed_kb,
        name = info.name,
    )
}

fn maintainer_script(extra: &str) -> String {
    format!("#!/bin/sh\nset -e\n{extra}exit 0\n", extra = extra)
}

pub fn build_deb(
    info: &AppInfo,
    app_binary: &[u8],
    icon: Option<&[u8]>,
    file_icon: Option<&[u8]>,
    readme: &str,
) -> Vec<u8> {
    let bin_name = executable_name(&info.id);
    let mut data_tar = Vec::new();
    tar_append_file(
        &mut data_tar,
        &format!("./usr/bin/{}", bin_name),
        app_binary,
        0o755,
    );
    tar_append_file(
        &mut data_tar,
        &format!("./usr/share/applications/{}.desktop", info.id),
        desktop_entry(info, &format!("{} %f", info.id), &info.id).as_bytes(),
        0o644,
    );
    tar_append_file(
        &mut data_tar,
        &format!("./usr/share/mime/packages/{}.xml", info.id),
        mime_xml().as_bytes(),
        0o644,
    );
    tar_append_file(
        &mut data_tar,
        &format!("./usr/share/doc/{}/README.md", info.id),
        readme.as_bytes(),
        0o644,
    );
    if let Some(icon) = icon {
        tar_append_file(
            &mut data_tar,
            &format!("./usr/share/icons/hicolor/256x256/apps/{}.png", info.id),
            icon,
            0o644,
        );
    }
    if let Some(icon) = file_icon {
        tar_append_file(
            &mut data_tar,
            "./usr/share/icons/hicolor/256x256/mimetypes/application-x-turtly.png",
            icon,
            0o644,
        );
    }
    let data_tar = tar_finish(data_tar);

    let installed_kb = (data_tar.len() as u64).div_ceil(1024);
    let mut control_tar = Vec::new();
    tar_append_file(
        &mut control_tar,
        "./control",
        control_text(info, installed_kb).as_bytes(),
        0o644,
    );
    let postinst = maintainer_script(
        "command -v update-mime-database >/dev/null 2>&1 && update-mime-database /usr/share/mime || true\n\
         command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database /usr/share/applications || true\n",
    );
    let postrm = maintainer_script(
        "command -v update-mime-database >/dev/null 2>&1 && update-mime-database /usr/share/mime || true\n\
         command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database /usr/share/applications || true\n",
    );
    tar_append_file(&mut control_tar, "./postinst", postinst.as_bytes(), 0o755);
    tar_append_file(&mut control_tar, "./postrm", postrm.as_bytes(), 0o755);
    let control_tar = tar_finish(control_tar);

    let mut deb = b"!<arch>\n".to_vec();
    ar_member(&mut deb, "debian-binary", b"2.0\n");
    ar_member(&mut deb, "control.tar", &control_tar);
    ar_member(&mut deb, "data.tar", &data_tar);
    deb
}

pub fn desktop_entry(info: &AppInfo, exec: &str, icon: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Comment=Run {name}, a Turtly program\n\
         Exec={exec}\n\
         Icon={icon}\n\
         Terminal=true\n\
         MimeType=application/x-turtly;\n\
         Categories=Development;Education;\n",
        name = info.name,
        exec = exec,
        icon = icon,
    )
}

pub fn runtime_desktop_entry(exec: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Turtly\n\
         Comment=Run a Turtly program\n\
         Exec={exec}\n\
         Icon=turtly\n\
         Terminal=true\n\
         MimeType=application/x-turtly;\n\
         Categories=Development;\n"
    )
}

pub fn mime_xml() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
     <mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n\
     \x20 <mime-type type=\"application/x-turtly\">\n\
     \x20   <comment>Turtly program</comment>\n\
     \x20   <glob pattern=\"*.trtl\"/>\n\
     \x20   <icon name=\"application-x-turtly\"/>\n\
     \x20 </mime-type>\n\
     </mime-info>\n"
        .to_string()
}

pub fn readme(info: &AppInfo, kind: &str) -> String {
    format!(
        "{name}\n\
         {underline}\n\
         Version {version}\n\n\
         This is a Turtly program exported as {kind}.\n\
         Entry file: {entry}\n\
         Permissions: {permissions}\n\n\
         Turtly runs programs on its own bytecode virtual machine. The runtime\n\
         and the compiled-at-startup program are included, so the app does not\n\
         need a separate Turtly installation.\n\n\
         File association: Turtly programs use the .trtl extension and the\n\
         application/x-turtly MIME type.\n",
        name = info.name,
        underline = "=".repeat(info.name.chars().count()),
        version = info.version,
        kind = kind,
        entry = info.entry,
        permissions = info.permissions.names().join(", ").if_empty("none"),
    )
}

trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}

impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}

pub fn windows_reg(info: &AppInfo) -> String {
    let exe = executable_name(&info.id);
    format!(
        "Windows Registry Editor Version 5.00\r\n\r\n\
         [HKEY_CURRENT_USER\\Software\\Classes\\.trtl]\r\n\
         @=\"Turtly.Program\"\r\n\r\n\
         [HKEY_CURRENT_USER\\Software\\Classes\\Turtly.Program]\r\n\
         @=\"Turtly program\"\r\n\r\n\
         [HKEY_CURRENT_USER\\Software\\Classes\\Turtly.Program\\DefaultIcon]\r\n\
         @=\"%LOCALAPPDATA%\\\\TurtlyApps\\\\{name}\\\\file-icon.ico\"\r\n\r\n\
         [HKEY_CURRENT_USER\\Software\\Classes\\Turtly.Program\\shell\\open\\command]\r\n\
         @=\"\\\"%LOCALAPPDATA%\\\\TurtlyApps\\\\{name}\\\\{exe}\\\" \\\"%1\\\"\"\r\n",
        name = info.name,
        exe = exe,
    )
}

pub fn windows_install_bat(info: &AppInfo) -> String {
    let exe = executable_name(&info.id);
    let folder = info.name.replace('"', "");
    format!(
        "@echo off\r\n\
         setlocal\r\n\
         set \"APPDIR=%LOCALAPPDATA%\\TurtlyApps\\{folder}\"\r\n\
         if not exist \"%APPDIR%\" mkdir \"%APPDIR%\"\r\n\
         copy /Y \"%~dp0{exe}\" \"%APPDIR%\\{exe}\" >nul\r\n\
         copy /Y \"%~dp0file-icon.ico\" \"%APPDIR%\\file-icon.ico\" >nul\r\n\
         reg add \"HKCU\\Software\\Classes\\.trtl\" /ve /d \"Turtly.Program\" /f >nul\r\n\
         reg add \"HKCU\\Software\\Classes\\Turtly.Program\\DefaultIcon\" /ve /d \"%APPDIR%\\file-icon.ico\" /f >nul\r\n\
         reg add \"HKCU\\Software\\Classes\\Turtly.Program\\shell\\open\\command\" /ve /d \"\\\"%APPDIR%\\{exe}\\\" \\\"%1\\\"\" /f >nul\r\n\
         echo Installed {name} to %APPDIR%\r\n\
         echo You can now open .trtl files with it.\r\n",
        folder = folder,
        exe = exe,
        name = info.name,
    )
}

pub fn unix_install_sh(info: &AppInfo) -> String {
    let exe = executable_name(&info.id);
    format!(
        "#!/bin/sh\n\
         set -eu\n\
         here=$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)\n\
         bindir=\"${{XDG_BIN_HOME:-$HOME/.local/bin}}\"\n\
         datadir=\"${{XDG_DATA_HOME:-$HOME/.local/share}}\"\n\
         mkdir -p \"$bindir\" \"$datadir/applications\" \"$datadir/mime/packages\"\n\
         install -m 755 \"$here/{exe}\" \"$bindir/{exe}\"\n\
         cp \"$here/{id}.desktop\" \"$datadir/applications/{id}.desktop\"\n\
         cp \"$here/{id}.xml\" \"$datadir/mime/packages/{id}.xml\"\n\
         if [ -f \"$here/{id}.png\" ]; then\n\
         \x20 mkdir -p \"$datadir/icons/hicolor/256x256/apps\"\n\
         \x20 cp \"$here/{id}.png\" \"$datadir/icons/hicolor/256x256/apps/{id}.png\"\n\
         fi\n\
         if [ -f \"$here/application-x-turtly.png\" ]; then\n\
         \x20 mkdir -p \"$datadir/icons/hicolor/256x256/mimetypes\"\n\
         \x20 cp \"$here/application-x-turtly.png\" \"$datadir/icons/hicolor/256x256/mimetypes/application-x-turtly.png\"\n\
         fi\n\
         command -v update-mime-database >/dev/null 2>&1 && update-mime-database \"$datadir/mime\" || true\n\
         command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database \"$datadir/applications\" || true\n\
         echo \"Installed {name} to $bindir/{exe}\"\n",
        exe = exe,
        id = info.id,
        name = info.name,
    )
}

pub fn build_zip(
    info: &AppInfo,
    app_binary: &[u8],
    icon: Option<&[u8]>,
    file_icon: Option<&[u8]>,
) -> Vec<u8> {
    let exe = executable_name(&info.id);
    let mut zip = ZipBuilder::new();
    zip.add(&exe, app_binary.to_vec(), 0o755);
    zip.add_text("README.txt", readme(info, "a portable ZIP"));
    zip.add_text(
        format!("{}.desktop", info.id),
        desktop_entry(info, &format!("{} %f", info.id), &info.id),
    );
    zip.add_text(format!("{}.xml", info.id), mime_xml());
    zip.add(
        "install-linux.sh",
        unix_install_sh(info).into_bytes(),
        0o755,
    );
    zip.add_text("install-windows.bat", windows_install_bat(info));
    zip.add_text("turtly-file.reg", windows_reg(info));
    zip.add("file-icon.ico", BUNDLED_FILE_ICON_ICO.to_vec(), 0o644);
    if let Some(icon) = icon {
        zip.add(format!("{}.png", info.id), icon.to_vec(), 0o644);
    }
    if let Some(icon) = file_icon {
        zip.add("application-x-turtly.png", icon.to_vec(), 0o644);
    }
    zip.finish()
}

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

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

fn gzip_store(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0, 0x03];
    if data.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xff, 0xff]);
    } else {
        let chunks: Vec<&[u8]> = data.chunks(65_535).collect();
        for (index, chunk) in chunks.iter().enumerate() {
            out.push(if index + 1 == chunks.len() {
                0x01
            } else {
                0x00
            });
            let len = chunk.len() as u16;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(chunk);
        }
    }
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

fn unique_temp_dir(label: &str) -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("I couldn't read the clock: {e}"))?
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("turtly-{label}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("I couldn't make a temporary folder: {e}"))?;
    Ok(dir)
}

pub fn build_tar_gz(
    info: &AppInfo,
    app_binary: &[u8],
    icon: Option<&[u8]>,
    file_icon: Option<&[u8]>,
) -> Vec<u8> {
    let exe = executable_name(&info.id);
    let mut tar = Vec::new();
    tar_append_file(&mut tar, &exe, app_binary, 0o755);
    tar_append_file(
        &mut tar,
        &format!("{}.desktop", info.id),
        desktop_entry(info, &format!("{} %f", info.id), &info.id).as_bytes(),
        0o644,
    );
    tar_append_file(
        &mut tar,
        &format!("{}.xml", info.id),
        mime_xml().as_bytes(),
        0o644,
    );
    tar_append_file(
        &mut tar,
        "README.txt",
        readme(info, "a portable Linux archive").as_bytes(),
        0o644,
    );
    tar_append_file(
        &mut tar,
        "install-linux.sh",
        unix_install_sh(info).as_bytes(),
        0o755,
    );
    if let Some(icon) = icon {
        tar_append_file(&mut tar, &format!("{}.png", info.id), icon, 0o644);
    }
    if let Some(icon) = file_icon {
        tar_append_file(&mut tar, "application-x-turtly.png", icon, 0o644);
    }
    tar_append_file(&mut tar, "file-icon.ico", BUNDLED_FILE_ICON_ICO, 0o644);
    gzip_store(&tar_finish(tar))
}

pub fn build_appimage(
    info: &AppInfo,
    app_binary: &[u8],
    icon: Option<&[u8]>,
    file_icon: Option<&[u8]>,
    out: &Path,
) -> Result<(), String> {
    if std::env::consts::ARCH != "x86_64" {
        return Err(
            "AppImage export currently includes the x86_64 runtime only. Build on an x86_64 Linux computer."
                .to_string(),
        );
    }
    let dir = unique_temp_dir("appimage")?;
    let result = (|| {
        let appdir = dir.join(format!("{}.AppDir", info.id));
        let bin_dir = appdir.join("usr/bin");
        let app_dir = appdir.join("usr/share/applications");
        let mime_dir = appdir.join("usr/share/mime/packages");
        let icon_dir = appdir.join("usr/share/icons/hicolor/256x256/apps");
        let mime_icon_dir = appdir.join("usr/share/icons/hicolor/256x256/mimetypes");
        for path in [&bin_dir, &app_dir, &mime_dir, &icon_dir, &mime_icon_dir] {
            fs::create_dir_all(path)
                .map_err(|e| format!("I couldn't prepare the AppImage: {e}"))?;
        }
        let exe = executable_name(&info.id);
        fs::write(bin_dir.join(&exe), app_binary)
            .map_err(|e| format!("I couldn't write the AppImage program: {e}"))?;
        let app_run = format!(
            "#!/bin/sh\nset -eu\nhere=$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)\nexec \"$here/usr/bin/{exe}\" \"$@\"\n"
        );
        fs::write(appdir.join("AppRun"), app_run)
            .map_err(|e| format!("I couldn't write AppRun: {e}"))?;
        let desktop = desktop_entry(info, &format!("{exe} %f"), &info.id);
        fs::write(appdir.join(format!("{}.desktop", info.id)), &desktop)
            .map_err(|e| format!("I couldn't write the AppImage desktop entry: {e}"))?;
        fs::write(app_dir.join(format!("{}.desktop", info.id)), desktop)
            .map_err(|e| format!("I couldn't write the AppImage desktop entry: {e}"))?;
        fs::write(mime_dir.join(format!("{}.xml", info.id)), mime_xml())
            .map_err(|e| format!("I couldn't write the AppImage MIME entry: {e}"))?;
        let app_icon = icon.unwrap_or(BUNDLED_APP_ICON);
        let mime_icon = file_icon.unwrap_or(BUNDLED_FILE_ICON);
        fs::write(appdir.join(format!("{}.png", info.id)), app_icon)
            .map_err(|e| format!("I couldn't write the AppImage icon: {e}"))?;
        fs::write(appdir.join(".DirIcon"), app_icon)
            .map_err(|e| format!("I couldn't write the AppImage icon: {e}"))?;
        fs::write(icon_dir.join(format!("{}.png", info.id)), app_icon)
            .map_err(|e| format!("I couldn't write the AppImage icon: {e}"))?;
        fs::write(mime_icon_dir.join("application-x-turtly.png"), mime_icon)
            .map_err(|e| format!("I couldn't write the AppImage file icon: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(appdir.join("AppRun"), fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("I couldn't make AppRun runnable: {e}"))?;
            fs::set_permissions(bin_dir.join(&exe), fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("I couldn't make the AppImage program runnable: {e}"))?;
        }
        let squash = dir.join("filesystem.squashfs");
        let output = Command::new("mksquashfs")
            .arg(&appdir)
            .arg(&squash)
            .args(["-root-owned", "-noappend", "-comp", "gzip", "-quiet"])
            .output()
            .map_err(|e| {
                format!(
                    "AppImage export needs `mksquashfs` from squashfs-tools, but I couldn't run it: {e}"
                )
            })?;
        if !output.status.success() {
            return Err(format!(
                "`mksquashfs` couldn't build the AppImage: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let filesystem = fs::read(&squash)
            .map_err(|e| format!("I couldn't read the AppImage filesystem: {e}"))?;
        let mut image = Vec::with_capacity(APPIMAGE_RUNTIME.len() + filesystem.len());
        image.extend_from_slice(APPIMAGE_RUNTIME);
        image.extend_from_slice(&filesystem);
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("I couldn't create `{}`: {e}", parent.display()))?;
            }
        }
        fs::write(out, image).map_err(|e| format!("I couldn't write `{}`: {e}", out.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(out, fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("I couldn't make `{}` runnable: {e}", out.display()))?;
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

fn find_nfpm() -> Result<String, String> {
    let candidates = std::env::var("TURTLY_NFPM")
        .ok()
        .into_iter()
        .chain(std::iter::once("nfpm".to_string()));
    for candidate in candidates {
        if Command::new(&candidate).arg("--version").output().is_ok() {
            return Ok(candidate);
        }
    }
    Err(
        "RPM export uses nfpm. Install nfpm from https://nfpm.goreleaser.com, put it on PATH, or set TURTLY_NFPM to its full path."
            .to_string(),
    )
}

pub fn build_rpm(
    info: &AppInfo,
    app_binary: &[u8],
    icon: Option<&[u8]>,
    file_icon: Option<&[u8]>,
    readme_text: &str,
    out: &Path,
) -> Result<(), String> {
    let nfpm = find_nfpm()?;
    let dir = unique_temp_dir("rpm")?;
    let result = (|| {
        let root = dir.join("root");
        let bin_dir = root.join("usr/bin");
        let apps_dir = root.join("usr/share/applications");
        let mime_dir = root.join("usr/share/mime/packages");
        let doc_dir = root.join(format!("usr/share/doc/{}", info.id));
        let icon_dir = root.join("usr/share/icons/hicolor/256x256/apps");
        let mime_icon_dir = root.join("usr/share/icons/hicolor/256x256/mimetypes");
        for path in [
            &bin_dir,
            &apps_dir,
            &mime_dir,
            &doc_dir,
            &icon_dir,
            &mime_icon_dir,
        ] {
            fs::create_dir_all(path)
                .map_err(|e| format!("I couldn't prepare the RPM package: {e}"))?;
        }
        let exe = executable_name(&info.id);
        fs::write(bin_dir.join(&exe), app_binary)
            .map_err(|e| format!("I couldn't write the RPM program: {e}"))?;
        fs::write(
            apps_dir.join(format!("{}.desktop", info.id)),
            desktop_entry(info, &format!("{} %f", info.id), &info.id),
        )
        .map_err(|e| format!("I couldn't write the RPM desktop entry: {e}"))?;
        fs::write(mime_dir.join(format!("{}.xml", info.id)), mime_xml())
            .map_err(|e| format!("I couldn't write the RPM MIME entry: {e}"))?;
        fs::write(doc_dir.join("README.md"), readme_text)
            .map_err(|e| format!("I couldn't write the RPM README: {e}"))?;
        if let Some(icon) = icon {
            fs::write(icon_dir.join(format!("{}.png", info.id)), icon)
                .map_err(|e| format!("I couldn't write the RPM icon: {e}"))?;
        }
        if let Some(icon) = file_icon {
            fs::write(mime_icon_dir.join("application-x-turtly.png"), icon)
                .map_err(|e| format!("I couldn't write the RPM file icon: {e}"))?;
        }
        let post = maintainer_script(
            "command -v update-mime-database >/dev/null 2>&1 && update-mime-database /usr/share/mime || true\n\
             command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database /usr/share/applications || true\n",
        );
        fs::write(dir.join("postinstall.sh"), &post)
            .map_err(|e| format!("I couldn't write the RPM install script: {e}"))?;
        fs::write(dir.join("postremove.sh"), &post)
            .map_err(|e| format!("I couldn't write the RPM remove script: {e}"))?;
        let mut contents = String::new();
        let mut push = |src: &Path, dst: &str, mode: u32| {
            contents.push_str(&format!(
                "  - src: {}\n    dst: {dst}\n    file_info:\n      mode: 0{mode:o}\n",
                yaml_quote(&src.to_string_lossy())
            ));
        };
        push(&bin_dir.join(&exe), &format!("/usr/bin/{exe}"), 0o755);
        push(
            &apps_dir.join(format!("{}.desktop", info.id)),
            &format!("/usr/share/applications/{}.desktop", info.id),
            0o644,
        );
        push(
            &mime_dir.join(format!("{}.xml", info.id)),
            &format!("/usr/share/mime/packages/{}.xml", info.id),
            0o644,
        );
        push(
            &doc_dir.join("README.md"),
            &format!("/usr/share/doc/{}/README.md", info.id),
            0o644,
        );
        if icon.is_some() {
            push(
                &icon_dir.join(format!("{}.png", info.id)),
                &format!("/usr/share/icons/hicolor/256x256/apps/{}.png", info.id),
                0o644,
            );
        }
        if file_icon.is_some() {
            push(
                &mime_icon_dir.join("application-x-turtly.png"),
                "/usr/share/icons/hicolor/256x256/mimetypes/application-x-turtly.png",
                0o644,
            );
        }
        let config = format!(
            "name: {name}\n\
             arch: {arch}\n\
             platform: linux\n\
             version: {version}\n\
             release: \"1\"\n\
             section: utils\n\
             priority: optional\n\
             maintainer: Turtly <turtly@example.invalid>\n\
             description: {description}\n\
             vendor: Turtly\n\
             homepage: https://example.invalid/turtly\n\
             license: MIT\n\
             contents:\n{contents}\
             scripts:\n\
             \x20 postinstall: {postinstall}\n\
             \x20 postremove: {postremove}\n",
            name = yaml_quote(&info.id),
            arch = rpm_arch(),
            version = yaml_quote(&info.version),
            description = yaml_quote(&info.name),
            contents = contents,
            postinstall = yaml_quote(&dir.join("postinstall.sh").to_string_lossy()),
            postremove = yaml_quote(&dir.join("postremove.sh").to_string_lossy()),
        );
        fs::write(dir.join("nfpm.yaml"), config)
            .map_err(|e| format!("I couldn't write the RPM configuration: {e}"))?;
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("I couldn't create `{}`: {e}", parent.display()))?;
            }
        }
        let target = if out.is_absolute() {
            out.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|e| format!("I couldn't find the current folder: {e}"))?
                .join(out)
        };
        let status = Command::new(&nfpm)
            .args(["package", "-f", "nfpm.yaml", "-p", "rpm", "-t"])
            .arg(&target)
            .current_dir(&dir)
            .output()
            .map_err(|e| format!("I couldn't run nfpm: {e}"))?;
        if !status.status.success() {
            return Err(format!(
                "nfpm couldn't build the RPM: {}",
                String::from_utf8_lossy(&status.stderr).trim()
            ));
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

fn yaml_quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn rpm_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        "x86" => "i686",
        "arm" => "armv7hl",
        other => other,
    }
}

pub fn build_aur(
    info: &AppInfo,
    app_binary: &[u8],
    source: &str,
    icon: Option<&[u8]>,
    file_icon: Option<&[u8]>,
    out: &Path,
) -> Result<Vec<PathBuf>, String> {
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("I couldn't create `{}`: {e}", parent.display()))?;
        }
    }
    let source_dir = out.join(&info.id);
    let bin_dir = out.join(format!("{}-bin", info.id));
    fs::create_dir_all(&source_dir)
        .map_err(|e| format!("I couldn't create `{}`: {e}", source_dir.display()))?;
    fs::create_dir_all(&bin_dir)
        .map_err(|e| format!("I couldn't create `{}`: {e}", bin_dir.display()))?;

    let exe = executable_name(&info.id);
    let desktop_name = format!("{}.desktop", info.id);
    let mime_name = format!("{}.xml", info.id);
    let icon_name = format!("{}.png", info.id);
    let mime_icon_name = "application-x-turtly.png".to_string();
    let install_name = format!("{}.install", info.id);
    let source_name = format!("{}.trtl", info.id);
    let desktop = desktop_entry(info, &format!("{exe} %f"), &info.id);
    let mime = mime_xml();
    let install_script = "post_install() {\n\
         \x20 command -v update-mime-database >/dev/null 2>&1 && update-mime-database /usr/share/mime || true\n\
         \x20 command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database /usr/share/applications || true\n\
         }\n\
         post_upgrade() { post_install; }\n\
         post_remove() { post_install; }\n"
        .to_string();
    let app_icon = icon.unwrap_or(BUNDLED_APP_ICON);
    let mime_icon = file_icon.unwrap_or(BUNDLED_FILE_ICON);

    let source_files: Vec<(&str, Vec<u8>)> = vec![
        (&source_name, source.as_bytes().to_vec()),
        (&desktop_name, desktop.as_bytes().to_vec()),
        (&mime_name, mime.as_bytes().to_vec()),
        (&icon_name, app_icon.to_vec()),
        (&mime_icon_name, mime_icon.to_vec()),
        (&install_name, install_script.as_bytes().to_vec()),
    ];
    for (name, bytes) in &source_files {
        fs::write(source_dir.join(name), bytes)
            .map_err(|e| format!("I couldn't write `{}`: {e}", name))?;
    }
    let source_sums = source_files
        .iter()
        .map(|(_, bytes)| format!("'{}'", sha256_hex(bytes)))
        .collect::<Vec<_>>()
        .join(" ");

    let no_input = if info.permissions.input {
        ""
    } else {
        " --no-input"
    };
    let source_pkgbuild = format!(
        "pkgname={pkgname}\n\
         pkgver={pkgver}\n\
         pkgrel=1\n\
         pkgdesc={pkgdesc}\n\
         arch=('x86_64' 'aarch64')\n\
         url='https://example.invalid/turtly'\n\
         license=('MIT')\n\
         depends=('turtly' 'glibc')\n\
         install={install}\n\
         source=({sources})\n\
         sha256sums=({sums})\n\
         \n\
         package() {{\n\
                  \x20 turtly export \"$srcdir/{source_name}\" --format app --out \"$pkgdir/usr/bin/{exe}\" --name {name_arg} --version \"$pkgver\"{no_input}\n\
         \x20 install -Dm644 \"$srcdir/{desktop_name}\" \"$pkgdir/usr/share/applications/{desktop_name}\"\n\
         \x20 install -Dm644 \"$srcdir/{mime_name}\" \"$pkgdir/usr/share/mime/packages/{mime_name}\"\n\
         \x20 install -Dm644 \"$srcdir/{icon_name}\" \"$pkgdir/usr/share/icons/hicolor/256x256/apps/{icon_name}\"\n\
         \x20 install -Dm644 \"$srcdir/{mime_icon_name}\" \"$pkgdir/usr/share/icons/hicolor/256x256/mimetypes/{mime_icon_name}\"\n\
         }}\n",
        pkgname = shell_quote(&info.id),
        pkgver = shell_quote(&arch_version(&info.version)),
        pkgdesc = shell_quote(&format!("{} — a Turtly application", info.name)),
        install = shell_quote(&install_name),
        sources = source_files
            .iter()
            .map(|(name, _)| shell_quote(name))
            .collect::<Vec<_>>()
            .join(" "),
        sums = source_sums,
        exe = exe,
        source_name = source_name,
        name_arg = shell_quote(&info.name),
        no_input = no_input,
        desktop_name = desktop_name,
        mime_name = mime_name,
        icon_name = icon_name,
        mime_icon_name = mime_icon_name,
    );
    fs::write(source_dir.join("PKGBUILD"), &source_pkgbuild)
        .map_err(|e| format!("I couldn't write the source PKGBUILD: {e}"))?;
    let source_srcinfo = srcinfo(
        info,
        &format!("{} — a Turtly application", info.name),
        &install_name,
        &source_files
            .iter()
            .map(|(name, _)| (*name).to_string())
            .collect::<Vec<_>>(),
        &source_files
            .iter()
            .map(|(_, bytes)| sha256_hex(bytes))
            .collect::<Vec<_>>(),
        false,
    );
    fs::write(source_dir.join(".SRCINFO"), source_srcinfo)
        .map_err(|e| format!("I couldn't write the source .SRCINFO: {e}"))?;

    let bin_files: Vec<(&str, Vec<u8>)> = vec![
        (&exe, app_binary.to_vec()),
        (&desktop_name, desktop.as_bytes().to_vec()),
        (&mime_name, mime.as_bytes().to_vec()),
        (&icon_name, app_icon.to_vec()),
        (&mime_icon_name, mime_icon.to_vec()),
        (&install_name, install_script.as_bytes().to_vec()),
    ];
    for (name, bytes) in &bin_files {
        fs::write(bin_dir.join(name), bytes)
            .map_err(|e| format!("I couldn't write `{}`: {e}", name))?;
    }
    let bin_sums = bin_files
        .iter()
        .map(|(_, bytes)| format!("'{}'", sha256_hex(bytes)))
        .collect::<Vec<_>>()
        .join(" ");
    let bin_name = format!("{}-bin", info.id);
    let bin_pkgbuild = format!(
        "pkgname={pkgname}\n\
         pkgver={pkgver}\n\
         pkgrel=1\n\
         pkgdesc={pkgdesc}\n\
         arch=({arch})\n\
         url='https://example.invalid/turtly'\n\
         license=('MIT')\n\
         depends=('glibc')\n\
         install={install}\n\
         source=({sources})\n\
         sha256sums=({sums})\n\
         \n\
         package() {{\n\
         \x20 install -Dm755 \"$srcdir/{exe}\" \"$pkgdir/usr/bin/{exe}\"\n\
         \x20 install -Dm644 \"$srcdir/{desktop_name}\" \"$pkgdir/usr/share/applications/{desktop_name}\"\n\
         \x20 install -Dm644 \"$srcdir/{mime_name}\" \"$pkgdir/usr/share/mime/packages/{mime_name}\"\n\
         \x20 install -Dm644 \"$srcdir/{icon_name}\" \"$pkgdir/usr/share/icons/hicolor/256x256/apps/{icon_name}\"\n\
         \x20 install -Dm644 \"$srcdir/{mime_icon_name}\" \"$pkgdir/usr/share/icons/hicolor/256x256/mimetypes/{mime_icon_name}\"\n\
         }}\n",
        pkgname = shell_quote(&bin_name),
        pkgver = shell_quote(&arch_version(&info.version)),
        pkgdesc = shell_quote(&format!("{} — a prebuilt Turtly application", info.name)),
        arch = shell_quote(pacman_arch()),
        install = shell_quote(&install_name),
        sources = bin_files
            .iter()
            .map(|(name, _)| shell_quote(name))
            .collect::<Vec<_>>()
            .join(" "),
        sums = bin_sums,
        exe = exe,
        desktop_name = desktop_name,
        mime_name = mime_name,
        icon_name = icon_name,
        mime_icon_name = mime_icon_name,
    );
    fs::write(bin_dir.join("PKGBUILD"), &bin_pkgbuild)
        .map_err(|e| format!("I couldn't write the binary PKGBUILD: {e}"))?;
    let bin_srcinfo = srcinfo(
        info,
        &format!("{} — a prebuilt Turtly application", info.name),
        &install_name,
        &bin_files
            .iter()
            .map(|(name, _)| (*name).to_string())
            .collect::<Vec<_>>(),
        &bin_files
            .iter()
            .map(|(_, bytes)| sha256_hex(bytes))
            .collect::<Vec<_>>(),
        true,
    );
    fs::write(bin_dir.join(".SRCINFO"), bin_srcinfo)
        .map_err(|e| format!("I couldn't write the binary .SRCINFO: {e}"))?;
    Ok(vec![source_dir, bin_dir])
}

fn srcinfo(
    info: &AppInfo,
    description: &str,
    install: &str,
    sources: &[String],
    sums: &[String],
    binary: bool,
) -> String {
    let name = if binary {
        format!("{}-bin", info.id)
    } else {
        info.id.clone()
    };
    let arch = if binary {
        pacman_arch().to_string()
    } else {
        "x86_64".to_string()
    };
    let mut out = format!(
        "pkgbase = {name}\n\
         \x20 pkgdesc = {description}\n\
         \x20 pkgver = {version}\n\
         \x20 pkgrel = 1\n\
         \x20 url = https://example.invalid/turtly\n\
         \x20 arch = {arch}\n\
         \x20 license = MIT\n\
         \x20 install = {install}\n",
        version = arch_version(&info.version),
    );
    if binary {
        out.push_str("  depends = glibc\n");
    } else {
        out.push_str("  depends = turtly\n  depends = glibc\n  arch = aarch64\n");
    }
    for source in sources {
        out.push_str(&format!("  source = {source}\n"));
    }
    for sum in sums {
        out.push_str(&format!("  sha256sums = {sum}\n"));
    }
    out.push_str(&format!("\npkgname = {name}\n"));
    out
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn arch_version(version: &str) -> String {
    let mut out = String::new();
    for ch in version.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '+' {
            out.push(ch);
        } else if !out.ends_with('.') {
            out.push('.');
        }
    }
    let out = out.trim_matches('.').to_string();
    if out.is_empty() {
        "0.1.0".to_string()
    } else {
        out
    }
}

fn pacman_arch() -> &'static str {
    std::env::consts::ARCH
}

pub fn export_standalone(
    runtime: &Path,
    out: &Path,
    info: &AppInfo,
    source: &str,
) -> Result<(), String> {
    let payload = encode_payload(info, source);
    export_app(runtime, out, &payload)
}

pub fn read_optional(path: &Path) -> Option<Vec<u8>> {
    if path.is_file() {
        fs::read(path).ok()
    } else {
        None
    }
}

pub fn default_output(info: &AppInfo, format: &str) -> PathBuf {
    let deb_arch = debian_arch();
    match format {
        "zip" => PathBuf::from(format!("{}-{}.zip", info.id, info.version)),
        "tar.gz" => PathBuf::from(format!(
            "{}-{}-linux-{}.tar.gz",
            info.id,
            info.version,
            std::env::consts::ARCH
        )),
        "appimage" => PathBuf::from(format!(
            "{}-{}-{}.AppImage",
            info.id,
            info.version,
            std::env::consts::ARCH
        )),
        "deb" => PathBuf::from(format!("{}_{}_{}.deb", info.id, info.version, deb_arch)),
        "rpm" => PathBuf::from(format!("{}-{}-1.{}.rpm", info.id, info.version, rpm_arch())),
        "aur" => PathBuf::from(format!("{}-aur", info.id)),
        _ => PathBuf::from(executable_name(&info.id)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectTemplate {
    Console,
    Library,
    App,
    Game,
}

impl ProjectTemplate {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "console" => Some(Self::Console),
            "library" => Some(Self::Library),
            "app" => Some(Self::App),
            "game" => Some(Self::Game),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Console => "console",
            Self::Library => "library",
            Self::App => "app",
            Self::Game => "game",
        }
    }
}

fn manifest_file(display_name: &str, id: &str) -> String {
    format!(
        "name = \"{display_name}\"\n\
         id = \"{id}\"\n\
         version = \"0.1.0\"\n\
         entry = \"main.trtl\"\n\
         permissions = [\"console\", \"input\"]\n"
    )
}

fn readme_file(display_name: &str, template: ProjectTemplate, files: &[&str]) -> String {
    let listing = files
        .iter()
        .map(|file| format!("  {file}"))
        .collect::<Vec<_>>()
        .join("\n");
    let body = match template {
        ProjectTemplate::Console => {
            "A Turtly console program.\n\n\
             Run it:\n\n\
             ```sh\n\
             turtly run main.trtl\n\
             ```\n\n\
             Build a standalone app:\n\n\
             ```sh\n\
             turtly export main.trtl --format app\n\
             ```\n\n\
             Build a Debian package:\n\n\
             ```sh\n\
             turtly export main.trtl --format deb\n\
             ```\n"
        }
        ProjectTemplate::Library => {
            "A reusable Turtly library with exported functions and tests.\n\n\
             Run the demo entry program:\n\n\
             ```sh\n\
             turtly run main.trtl\n\
             ```\n\n\
             Run the tests:\n\n\
             ```sh\n\
             turtly test .\n\
             ```\n\n\
             Other files import the library with `import \"lib.trtl\";` and call\n\
             its exported functions.\n"
        }
        ProjectTemplate::App => {
            "A Turtly console app that reads input and includes tests.\n\n\
             Run it:\n\n\
             ```sh\n\
             turtly run main.trtl\n\
             ```\n\n\
             Run the tests:\n\n\
             ```sh\n\
             turtly test .\n\
             ```\n\n\
             Build a standalone app or installer:\n\n\
             ```sh\n\
             turtly export main.trtl --format app\n\
             turtly export main.trtl --format deb\n\
             ```\n"
        }
        ProjectTemplate::Game => {
            "A small number-guessing game with tests.\n\n\
             Run it:\n\n\
             ```sh\n\
             turtly run main.trtl\n\
             ```\n\n\
             Run the tests:\n\n\
             ```sh\n\
             turtly test .\n\
             ```\n\n\
             Build a standalone app or installer:\n\n\
             ```sh\n\
             turtly export main.trtl --format app\n\
             turtly export main.trtl --format deb\n\
             ```\n"
        }
    };
    format!("# {display_name}\n\n{body}\n## Files\n\n```text\n{listing}\n```\n")
}

pub fn scaffold_files(display_name: &str, id: &str) -> Vec<(String, String)> {
    scaffold_files_for(display_name, id, ProjectTemplate::Console)
}

pub fn scaffold_files_for(
    display_name: &str,
    id: &str,
    template: ProjectTemplate,
) -> Vec<(String, String)> {
    let manifest = manifest_file(display_name, id);
    let mut files: Vec<(String, String)> = Vec::new();
    match template {
        ProjectTemplate::Console => {
            let main = format!("output.nl(\"Hello from {display_name}!\");\n");
            files.push(("main.trtl".to_string(), main));
            files.push(("turtly.toml".to_string(), manifest));
            let readme = readme_file(display_name, template, &["main.trtl", "turtly.toml"]);
            files.push(("README.md".to_string(), readme));
        }
        ProjectTemplate::Library => {
            let library = format!(
                "export func greet(name):\n\
                 \x20   return \"Hello from {display_name}, \" + name + \"!\";\n\
                 \n\
                 export func add(a, b):\n\
                 \x20   return a + b;\n"
            );
            let main = "import \"lib.trtl\";\n\n\
                        output.nl(greet(\"Turtly\"));\n\
                        output.nl(add(2, 3));\n"
                .to_string();
            let tests = format!(
                "import \"../lib.trtl\";\n\
                 \n\
                 func test_greet():\n\
                 \x20   assert_eq(greet(\"Ada\"), \"Hello from {display_name}, Ada!\");\n\
                 \n\
                 func test_add():\n\
                 \x20   assert_eq(add(2, 3), 5);\n"
            );
            files.push(("lib.trtl".to_string(), library));
            files.push(("main.trtl".to_string(), main));
            files.push(("tests/lib_test.trtl".to_string(), tests));
            files.push(("turtly.toml".to_string(), manifest));
            let readme = readme_file(
                display_name,
                template,
                &[
                    "lib.trtl",
                    "main.trtl",
                    "tests/lib_test.trtl",
                    "turtly.toml",
                ],
            );
            files.push(("README.md".to_string(), readme));
        }
        ProjectTemplate::App => {
            let greeting = "export func greeting(name):\n\
                            \x20   return \"Hello, \" + name + \"!\";\n"
                .to_string();
            let main = format!(
                "import \"greeting.trtl\";\n\
                 \n\
                 output.nl(\"Welcome to {display_name}!\");\n\
                 let name = input(\"What's your name? \");\n\
                 output.nl(greeting(name));\n"
            );
            let tests = "import \"../greeting.trtl\";\n\
                         \n\
                         func test_greeting():\n\
                         \x20   assert_eq(greeting(\"Ada\"), \"Hello, Ada!\");\n"
                .to_string();
            files.push(("greeting.trtl".to_string(), greeting));
            files.push(("main.trtl".to_string(), main));
            files.push(("tests/greeting_test.trtl".to_string(), tests));
            files.push(("turtly.toml".to_string(), manifest));
            let readme = readme_file(
                display_name,
                template,
                &[
                    "greeting.trtl",
                    "main.trtl",
                    "tests/greeting_test.trtl",
                    "turtly.toml",
                ],
            );
            files.push(("README.md".to_string(), readme));
        }
        ProjectTemplate::Game => {
            let compare = "export func compare(guess, target):\n\
                           \x20   if guess < target:\n\
                           \x20       return \"Too low!\";\n\
                           \x20   elif guess > target:\n\
                           \x20       return \"Too high!\";\n\
                           \x20   return \"You got it!\";\n"
                .to_string();
            let main = format!(
                "import \"lib/compare.trtl\";\n\
                 \n\
                 let target = random(1, 100);\n\
                 let tries = 0;\n\
                 \n\
                 output.nl(\"Welcome to {display_name}!\");\n\
                 output.nl(\"Guess a number from 1 to 100.\");\n\
                 while true:\n\
                 \x20   let guess = int(input(\"Your guess: \"));\n\
                 \x20   let tries += 1;\n\
                 \x20   let message = compare(guess, target);\n\
                 \x20   if guess == target:\n\
                 \x20       output.nl(message + \" You finished in \" + tries + \" tries!\");\n\
                 \x20       break;\n\
                 \x20   output.nl(message);\n"
            );
            let tests = "import \"../lib/compare.trtl\";\n\
                         \n\
                         func test_low():\n\
                         \x20   assert_eq(compare(2, 5), \"Too low!\");\n\
                         \n\
                         func test_high():\n\
                         \x20   assert_eq(compare(9, 5), \"Too high!\");\n\
                         \n\
                         func test_equal():\n\
                         \x20   assert_eq(compare(5, 5), \"You got it!\");\n"
                .to_string();
            files.push(("lib/compare.trtl".to_string(), compare));
            files.push(("main.trtl".to_string(), main));
            files.push(("tests/compare_test.trtl".to_string(), tests));
            files.push(("turtly.toml".to_string(), manifest));
            let readme = readme_file(
                display_name,
                template,
                &[
                    "lib/compare.trtl",
                    "main.trtl",
                    "tests/compare_test.trtl",
                    "turtly.toml",
                ],
            );
            files.push(("README.md".to_string(), readme));
        }
    }
    files
}

pub fn create_project(dir: &Path, display_name: &str) -> Result<Vec<PathBuf>, String> {
    create_project_with_template(dir, display_name, ProjectTemplate::Console)
}

pub fn create_project_with_template(
    dir: &Path,
    display_name: &str,
    template: ProjectTemplate,
) -> Result<Vec<PathBuf>, String> {
    if dir.exists() {
        let mut entries = fs::read_dir(dir)
            .map_err(|e| format!("I couldn't look inside `{}`: {e}", dir.display()))?;
        if entries.next().is_some() {
            return Err(format!(
                "`{}` already exists and isn't empty. Choose another name, or remove it first.",
                dir.display()
            ));
        }
    }
    fs::create_dir_all(dir).map_err(|e| format!("I couldn't create `{}`: {e}", dir.display()))?;
    let id = sanitize_id(
        dir.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("turtly-app"),
    );
    let id = if id.is_empty() {
        "turtly-app".to_string()
    } else {
        id
    };
    let mut written = Vec::new();
    for (name, contents) in scaffold_files_for(display_name, &id, template) {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("I couldn't create `{}`: {e}", parent.display()))?;
        }
        fs::write(&path, contents)
            .map_err(|e| format!("I couldn't write `{}`: {e}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod macho_tests {
    use super::*;

    fn put32(data: &mut [u8], at: usize, value: u32) {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn put64(data: &mut [u8], at: usize, value: u64) {
        data[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn put_name(data: &mut [u8], at: usize, text: &str) {
        data[at..at + 16].copy_from_slice(&macho_name16(text));
    }

    fn sample_macho() -> Vec<u8> {
        let mut data = vec![0u8; 0x4000];
        put32(&mut data, 0, MACHO_MAGIC_64);
        put32(&mut data, 4, 0x0100_000c);
        put32(&mut data, 8, 0);
        put32(&mut data, 12, 2);
        put32(&mut data, 16, 3);
        put32(&mut data, 20, 152 + 72 + 24);
        put32(&mut data, 24, 0);
        put32(&mut data, 28, 0);

        let text = 32;
        put32(&mut data, text, MACHO_LC_SEGMENT_64);
        put32(&mut data, text + 4, 152);
        put_name(&mut data, text + 8, "__TEXT");
        put64(&mut data, text + 24, 0x1_0000_0000);
        put64(&mut data, text + 32, 0x2000);
        put64(&mut data, text + 40, 0);
        put64(&mut data, text + 48, 0x2000);
        put32(&mut data, text + 56, 5);
        put32(&mut data, text + 60, 5);
        put32(&mut data, text + 64, 1);
        put32(&mut data, text + 68, 0);

        let section = text + 72;
        put_name(&mut data, section, "__text");
        put_name(&mut data, section + 16, "__TEXT");
        put64(&mut data, section + 32, 0x1_0000_1000);
        put64(&mut data, section + 40, 0x100);
        put32(&mut data, section + 48, 0x1000);
        put32(&mut data, section + 52, 4);
        put32(&mut data, section + 56, 0);
        put32(&mut data, section + 60, 0);
        put32(&mut data, section + 64, 0x8000_0400);
        put32(&mut data, section + 68, 0);
        put32(&mut data, section + 72, 0);
        put32(&mut data, section + 76, 0);

        let edit = 184;
        put32(&mut data, edit, MACHO_LC_SEGMENT_64);
        put32(&mut data, edit + 4, 72);
        put_name(&mut data, edit + 8, "__LINKEDIT");
        put64(&mut data, edit + 24, 0x1_0000_2000);
        put64(&mut data, edit + 32, 0x2000);
        put64(&mut data, edit + 40, 0x2000);
        put64(&mut data, edit + 48, 0x2000);
        put32(&mut data, edit + 56, 1);
        put32(&mut data, edit + 60, 1);
        put32(&mut data, edit + 64, 0);
        put32(&mut data, edit + 68, 0);

        let symtab = 256;
        put32(&mut data, symtab, MACHO_LC_SYMTAB);
        put32(&mut data, symtab + 4, 24);
        put32(&mut data, symtab + 8, 0x2100);
        put32(&mut data, symtab + 12, 1);
        put32(&mut data, symtab + 16, 0x2200);
        put32(&mut data, symtab + 20, 16);

        data[0x1000] = 0xc3;
        data
    }

    #[test]
    fn macho_payload_segment_is_inserted_before_linkedit() {
        let original = sample_macho();
        let mut data = original.clone();
        let payload = b"Turtly payload 1234567890";
        inject_macho_payload(&mut data, payload).unwrap();

        assert_eq!(data.len(), original.len() + 0x4000);
        assert_eq!(&data[0x2000..0x2000 + payload.len()], payload);
        assert!(data[0x2000 + payload.len()..0x6000]
            .iter()
            .all(|byte| *byte == 0));

        let info = parse_macho(&data).unwrap();
        assert_eq!(info.ncmds, 4);
        assert_eq!(info.payload, Some((0x2000, payload.len())));
        let linkedit = info
            .segments
            .iter()
            .find(|segment| macho_name_is(&segment.segname, "__LINKEDIT"))
            .unwrap();
        assert_eq!(linkedit.vmaddr, 0x1_0000_6000);
        assert_eq!(linkedit.vmsize, 0x2000);
        assert_eq!(linkedit.fileoff, 0x6000);
        assert_eq!(linkedit.filesize, 0x2000);
        let turtle = info
            .segments
            .iter()
            .find(|segment| macho_name_is(&segment.segname, "__TURTLY"))
            .unwrap();
        assert_eq!(turtle.vmaddr, 0x1_0000_2000);
        assert_eq!(turtle.vmsize, 0x4000);
        assert_eq!(turtle.fileoff, 0x2000);
        assert_eq!(turtle.filesize, 0x4000);

        let symtab = 32 + 152 + 152 + 72;
        assert_eq!(macho_u32(&data, symtab).unwrap(), MACHO_LC_SYMTAB);
        assert_eq!(macho_u32(&data, symtab + 8).unwrap(), 0x6100);
        assert_eq!(macho_u32(&data, symtab + 16).unwrap(), 0x6200);
    }

    #[test]
    fn macho_payload_round_trips_through_read_embedded_payload() {
        let mut data = sample_macho();
        let payload = b"Turtly payload 1234567890";
        inject_macho_payload(&mut data, payload).unwrap();
        let path = std::env::temp_dir().join(format!(
            "turtly-macho-{}-{}.bin",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::write(&path, &data).unwrap();
        let read = read_embedded_payload(&path).unwrap();
        fs::remove_file(&path).ok();
        assert_eq!(read.as_deref(), Some(payload.as_slice()));
    }

    #[test]
    fn malformed_macho_data_never_panics() {
        let mut state = 0xd1b5_4a32_d192_ed03u64;
        let sample = sample_macho();
        for round in 0..1000usize {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let mut data = if round % 3 == 0 {
                let len = (state % 4000) as usize;
                let mut bytes = vec![0u8; len];
                for byte in &mut bytes {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    *byte = (state >> 24) as u8;
                }
                bytes
            } else {
                sample.clone()
            };
            for _ in 0..((state % 8) + 1) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                if !data.is_empty() {
                    let at = (state as usize) % data.len();
                    data[at] = (state >> 32) as u8;
                }
            }
            let parsed = parse_macho(&data);
            let _ = macho_payload_range(&data);
            let _ = macho_page_size(&data);
            if let Ok(macho) = parsed {
                let _ = (macho.ncmds, macho.sizeofcmds, macho.payload);
            }
        }
    }
}
