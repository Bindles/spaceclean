//! Walk a folder, measure it, and collect junk that can be removed.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Folder levels kept in the map.
pub const DEPTH: usize = 2;
/// Files kept in the biggest-files list.
const TOP: usize = 8;

pub const KINDS: [&str; 8] = [
    "images", "video", "audio", "code", "docs", "archives", "apps", "other",
];

pub struct Tree {
    pub name: String,
    pub size: u64,
    pub files: u64,
    pub children: Vec<Tree>,
}

/// A set of files or folders that the user can remove.
pub struct Group {
    pub name: String,
    pub entries: Vec<(PathBuf, u64)>,
    pub size: u64,
    pub files: u64,
}

pub struct Scan {
    pub tree: Tree,
    pub kinds: Vec<(&'static str, u64)>,
    pub biggest: Vec<(PathBuf, u64)>,
    pub junk: Vec<Group>,
    /// Build output that a rebuild makes again. Never removed by --clean.
    pub build: Vec<Group>,
    pub total: u64,
    pub files: u64,
    pub dirs: u64,
    pub errors: u64,
}

struct Ctx {
    total: u64,
    files: u64,
    dirs: u64,
    errors: u64,
    seen: u64,
    kind_bytes: [u64; 8],
    biggest: Vec<(u64, PathBuf)>,
    temp: Vec<(PathBuf, u64)>,
    build: Vec<(PathBuf, u64, u64)>,
}

pub fn scan(root: &Path) -> Scan {
    let mut ctx = Ctx {
        total: 0,
        files: 0,
        dirs: 0,
        errors: 0,
        seen: 0,
        kind_bytes: [0; 8],
        biggest: Vec::new(),
        temp: Vec::new(),
        build: Vec::new(),
    };

    let tree = walk(root, &mut ctx, 0, false);
    eprint!("\r{}\r", " ".repeat(40));
    io::stderr().flush().ok();

    let mut junk: Vec<Group> = Vec::new();
    let mut caches: Vec<(String, PathBuf)> = Vec::new();
    for (name, path) in cache_dirs() {
        if path.starts_with(root) && path != root && path.is_dir() {
            caches.push((name.to_string(), path));
        }
    }
    for (name, path) in &caches {
        let (size, files) = dir_stat(path);
        if size > 0 {
            junk.push(Group {
                name: name.clone(),
                entries: vec![(path.clone(), size)],
                size,
                files,
            });
        }
    }

    let mut temp_entries: Vec<(PathBuf, u64)> = Vec::new();
    for (path, size) in &ctx.temp {
        if caches.iter().any(|(_, dir)| path.starts_with(dir)) {
            continue;
        }
        temp_entries.push((path.clone(), *size));
    }
    if !temp_entries.is_empty() {
        let size = temp_entries.iter().map(|(_, s)| *s).sum();
        let files = temp_entries.len() as u64;
        junk.push(Group {
            name: "temp files (*.tmp, *.bak, *~, …)".to_string(),
            entries: temp_entries,
            size,
            files,
        });
    }
    junk.sort_by(|a, b| b.size.cmp(&a.size));

    let mut build: Vec<Group> = Vec::new();
    for (path, size, files) in &ctx.build {
        if caches.iter().any(|(_, dir)| path.starts_with(dir)) {
            continue;
        }
        let name = path
            .strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string();
        build.push(Group {
            name,
            entries: vec![(path.clone(), *size)],
            size: *size,
            files: *files,
        });
    }
    build.sort_by(|a, b| b.size.cmp(&a.size));

    let kinds: Vec<(&'static str, u64)> = KINDS
        .iter()
        .zip(ctx.kind_bytes.iter())
        .filter(|(_, size)| **size > 0)
        .map(|(kind, size)| (*kind, *size))
        .collect();

    let mut biggest: Vec<(PathBuf, u64)> = ctx
        .biggest
        .iter()
        .map(|(size, path)| (path.clone(), *size))
        .collect();
    biggest.sort_by(|a, b| b.1.cmp(&a.1));

    Scan {
        tree,
        kinds,
        biggest,
        junk,
        build,
        total: ctx.total,
        files: ctx.files,
        dirs: ctx.dirs,
        errors: ctx.errors,
    }
}

/// Measure a folder. Children are kept only above the folder level
/// DEPTH, but the whole tree is always measured.
/// `in_build` is true inside build output, so it is not found twice.
fn walk(dir: &Path, ctx: &mut Ctx, level: usize, in_build: bool) -> Tree {
    let mut node = Tree {
        name: name_of(dir),
        size: 0,
        files: 0,
        children: Vec::new(),
    };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => {
            ctx.errors += 1;
            return node;
        }
    };

    let mut children: Vec<Tree> = Vec::new();
    for entry in entries.flatten() {
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(_) => continue,
        };
        if kind.is_symlink() {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() {
            ctx.dirs += 1;
            let matched = !in_build && is_build_dir(&path, &name_of(&path));
            let child = walk(&path, ctx, level + 1, in_build || matched);
            node.size += child.size;
            node.files += child.files;
            if matched && child.size > 0 {
                ctx.build.push((path.clone(), child.size, child.files));
            }
            if level < DEPTH && child.size > 0 {
                children.push(child);
            }
        } else {
            let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            node.size += size;
            node.files += 1;
            record(&path, size, ctx);
        }
    }

    if level < DEPTH {
        children.sort_by(|a, b| b.size.cmp(&a.size));
        node.children = children;
    }
    node
}

fn record(path: &Path, size: u64, ctx: &mut Ctx) {
    ctx.total += size;
    ctx.files += 1;
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    ctx.kind_bytes[kind_index(&extension)] += size;

    if ctx.biggest.len() < TOP {
        ctx.biggest.push((size, path.to_path_buf()));
        ctx.biggest.sort_by(|a, b| a.0.cmp(&b.0));
    } else if let Some(smallest) = ctx.biggest.first() {
        if size > smallest.0 {
            ctx.biggest[0] = (size, path.to_path_buf());
            ctx.biggest.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }

    if is_temp(&name_of(path)) {
        ctx.temp.push((path.to_path_buf(), size));
    }

    ctx.seen += 1;
    if ctx.seen % 4096 == 0 {
        eprint!("\r  reading {} files …", ctx.seen);
        io::stderr().flush().ok();
    }
}

fn name_of(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => path.display().to_string(),
    }
}

fn kind_index(extension: &str) -> usize {
    match extension {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "heic" | "avif"
        | "tif" | "tiff" | "raw" | "psd" => 0,
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" | "mpg" | "mpeg" => 1,
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "wma" | "opus" => 2,
        "rs" | "py" | "js" | "ts" | "jsx" | "tsx" | "c" | "cpp" | "cc" | "h" | "hpp" | "java"
        | "go" | "rb" | "php" | "cs" | "swift" | "kt" | "html" | "css" | "scss" | "json"
        | "toml" | "yaml" | "yml" | "xml" | "sql" | "sh" | "ps1" | "lua" => 3,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv"
        | "epub" | "mobi" | "rtf" | "odt" => 4,
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" | "zst" | "iso" | "dmg" | "cab" => 5,
        "exe" | "dll" | "msi" | "app" | "bin" | "so" | "dylib" | "sys" => 6,
        _ => 7,
    }
}

/** A folder that a rebuild makes again. Never removed by --clean. */
fn is_build_dir(path: &Path, name: &str) -> bool {
    match name {
        "node_modules" | "__pycache__" => true,
        "target" => path.parent().map_or(false, |p| p.join("Cargo.toml").is_file()),
        ".next" | ".nuxt" | ".parcel-cache" | ".turbo" => path
            .parent()
            .map_or(false, |p| p.join("package.json").is_file()),
        ".venv" | "venv" => path.join("pyvenv.cfg").is_file(),
        _ => false,
    }
}

fn is_temp(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with(".tmp")
        || name.ends_with(".temp")
        || name.ends_with(".bak")
        || name.ends_with(".dmp")
        || name.ends_with(".crdownload")
        || name.ends_with(".part")
        || name.ends_with(".~lock")
        || name.ends_with('~')
        || name.starts_with("~$")
        || name == ".ds_store"
        || name == "thumbs.db"
        || name == "desktop.ini"
}

fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

fn cache_dirs() -> Vec<(&'static str, PathBuf)> {
    let mut out: Vec<(&'static str, PathBuf)> = Vec::new();

    #[cfg(windows)]
    {
        if let Some(local) = env_path("LOCALAPPDATA") {
            out.push(("Windows temp", local.join("Temp")));
            out.push(("Windows internet cache", local.join("Microsoft").join("Windows").join("INetCache")));
            out.push(("Chrome cache", local.join("Google").join("Chrome").join("User Data").join("Default").join("Cache")));
            out.push(("Edge cache", local.join("Microsoft").join("Edge").join("User Data").join("Default").join("Cache")));
            out.push(("DirectX shader cache", local.join("D3DSCache")));
            out.push(("npm cache", local.join("npm-cache")));
            out.push(("pip cache", local.join("pip").join("cache")));
            out.push(("Yarn cache", local.join("Yarn").join("Cache")));
        }
        if let Some(roaming) = env_path("APPDATA") {
            out.push(("npm cache (roaming)", roaming.join("npm-cache")));
        }
    }

    #[cfg(not(windows))]
    {
        match env_path("XDG_CACHE_HOME") {
            Some(path) => out.push(("User cache", path)),
            None => {
                if let Some(home) = env_path("HOME") {
                    out.push(("User cache", home.join(".cache")));
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(home) = env_path("HOME") {
            out.push(("Library caches", home.join("Library").join("Caches")));
        }
    }

    out
}

/// Size and file count of one folder, without following symlinks.
fn dir_stat(dir: &Path) -> (u64, u64) {
    let mut size = 0;
    let mut files = 0;
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return (0, 0),
    };
    for entry in entries.flatten() {
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(_) => continue,
        };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            let (child_size, child_files) = dir_stat(&entry.path());
            size += child_size;
            files += child_files;
        } else {
            size += entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            files += 1;
        }
    }
    (size, files)
}
