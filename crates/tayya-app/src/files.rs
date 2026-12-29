//! Reading and writing files on disk.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Ending of our project files.
pub const EXT: &str = "afbox";
/// The ending they had before version 0.4. Such files open and are saved as they are.
pub const OLD_EXT: &str = "tayya";

pub fn is_project(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXT) || e.eq_ignore_ascii_case(OLD_EXT))
}

/// Writes to a second file first, so a crash or a full disk never leaves half a project behind.
pub fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    let say = |e: std::io::Error| format!("Can't save {}. {}", name_of(path), reason(&e));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(say)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    // The old file stays until the new one is safely on the disk, also when the power fails.
    let written = std::fs::File::create(&part).and_then(|mut f| {
        f.write_all(data)?;
        f.sync_all()
    });
    written.and_then(|()| std::fs::rename(&part, path)).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        say(e)
    })
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// Why a file can't be read or written, and what helps, in plain words.
fn reason(e: &std::io::Error) -> String {
    use std::io::ErrorKind::{IsADirectory, NotADirectory, NotFound, PermissionDenied, ReadOnlyFilesystem, StorageFull, WriteZero};
    // Windows says that another program has the file open with numbers of its own.
    let in_use = cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33));
    match e.kind() {
        _ if in_use => "It is open in another program. Close it there and try again.".into(),
        NotFound | NotADirectory => "It isn't there any more. It may have been moved, renamed or deleted.".into(),
        PermissionDenied | ReadOnlyFilesystem => "This place is protected. Choose another folder.".into(),
        StorageFull | WriteZero => "The disk is full. Make some room, or choose another disk.".into(),
        IsADirectory => "This is a folder, not a file.".into(),
        _ => e.to_string(),
    }
}

pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("Can't open {}. {}", name_of(path), reason(&e)))
}

/// Reads a project. Components from an older version learn the panel names of the built-in ones;
/// their shapes stay exactly as they were saved.
pub fn project(data: &[u8]) -> Result<tayya_model::Project, String> {
    let mut p = tayya_model::Project::from_file(data)?;
    for (id, text) in &mut p.components {
        let Some(now) = tayya_library::component(id) else { continue };
        if text.lines().any(|l| l.starts_with("panel ")) {
            continue;
        }
        let names = now.source.lines().filter(|l| l.starts_with("panel "));
        *text = text
            .lines()
            .map(|l| if l.starts_with("title ") { format!("title {}", now.title) } else { l.to_string() })
            .chain(names.map(String::from))
            .collect::<Vec<_>>()
            .join("\n");
    }
    // Before 0.8 some sizes had no name, and the window for sizes left them out.
    let design = p.drawings.first().and_then(|d| tayya_library::designs().iter().find(|l| l.code == d.name));
    tayya_library::size_names::name_sizes(&mut p.params, design);
    for d in &mut p.drawings {
        if let tayya_model::DrawingKind::OneUp(tayya_model::OneUp { own: Some(table), .. }) = &mut d.kind {
            tayya_library::size_names::name_sizes(table, None);
        }
    }
    Ok(p)
}

/// The person's own resizable designs.
pub fn my_designs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> =
        std::fs::read_dir(designs_folder()).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())).filter(|p| is_project(p)).collect();
    v.sort();
    v
}

pub fn designs_folder() -> PathBuf {
    crate::prefs::folder().join("My designs")
}

pub fn autosave_folder() -> PathBuf {
    crate::prefs::folder().join("Autosave")
}

/// Text that is safe as a file name on every system.
pub fn safe_name(t: &str) -> String {
    let s: String = t.chars().map(|c| if c.is_alphanumeric() || " .-_()".contains(c) { c } else { '-' }).collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() {
        "Drawing".into()
    } else {
        s
    }
}
