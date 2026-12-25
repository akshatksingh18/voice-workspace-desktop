//! The files a spoken name can mean: listing the ones in the user's folders and
//! picking those that fit. Only names are read, never contents, and neither
//! names nor folders are ever logged.

use super::names::{find, is_name, word_count, Found};
use serde::Serialize;
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Reading stops at whichever comes first.
const MOST_FILES: usize = 50_000;
const READS_FOR: Duration = Duration::from_secs(3);
/// How long a command waits for the list; a lost network folder can hang.
const WAITS_FOR: Duration = Duration::from_secs(4);

/// Files that show something and run nothing. Every other kind is shown in its
/// folder and never opened: programs, scripts, installers, shortcuts, web
/// pages, and documents that carry macros.
const OPENS: &[&str] = &[
    "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "tsv", "ppt",
    "pptx", "odp", "json", "xml", "epub", "png", "jpg", "jpeg", "gif", "webp", "heic", "bmp",
    "tif", "tiff", "mp3", "wav", "m4a", "flac", "ogg", "mp4", "mov", "mkv", "avi", "webm",
];

/// What people call a kind of file after its name: "the budget spreadsheet".
const KINDS: &[(&str, &[&str])] = &[
    ("spreadsheet", &["xls", "xlsx", "xlsm", "ods", "csv"]),
    ("workbook", &["xls", "xlsx", "xlsm", "ods"]),
    ("document", &["doc", "docx", "docm", "odt", "rtf", "pdf"]),
    ("doc", &["doc", "docx", "docm", "odt", "rtf"]),
    ("presentation", &["ppt", "pptx", "pptm", "odp"]),
    ("slides", &["ppt", "pptx", "pptm", "odp"]),
    ("powerpoint", &["ppt", "pptx", "pptm"]),
    ("picture", PICTURES),
    ("photo", PICTURES),
    ("image", PICTURES),
    ("video", &["mp4", "mov", "mkv", "avi", "webm"]),
    ("jpg", &["jpg", "jpeg"]),
    ("jpeg", &["jpg", "jpeg"]),
];
const PICTURES: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tif", "tiff",
];

/// One file. The interface gets what tells it apart from others like it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub name: String,
    /// The folder it is in, without the way there.
    folder: String,
    /// When it last changed, in Unix milliseconds.
    changed: u64,
    #[serde(skip)]
    pub path: PathBuf,
}

impl File {
    fn new(path: PathBuf, about: &Metadata) -> Option<Self> {
        let name = path.file_name()?.to_str()?.to_string();
        let folder = path.parent()?.file_name().unwrap_or_default();
        let changed = about
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .and_then(|time| u64::try_from(time.as_millis()).ok());
        Some(Self {
            folder: folder.to_string_lossy().into_owned(),
            changed: changed.unwrap_or_default(),
            name,
            path,
        })
    }

    fn kind(&self) -> String {
        let kind = self.path.extension().unwrap_or_default();
        kind.to_string_lossy().to_lowercase()
    }

    /// Its name without the kind.
    fn stem(&self) -> String {
        let stem = self.path.file_stem().unwrap_or_default();
        stem.to_string_lossy().into_owned()
    }

    /// Whether it may be opened, rather than shown in its folder.
    pub fn opens(&self) -> bool {
        OPENS.contains(&self.kind().as_str())
    }
}

/// Those that fit a spoken name, the last changed first, and whether the name
/// is clear enough to open a single one unasked.
pub struct Fitting {
    pub files: Vec<File>,
    pub clear: bool,
}

pub fn fitting(spoken: &str, files: &[File]) -> Fitting {
    let of = |found: Found, files: &[&File]| -> Vec<File> {
        match found {
            Found::One(place) => vec![files[place].clone()],
            Found::Several(places) => places.iter().map(|at| files[*at].clone()).collect(),
            Found::Nothing => vec![],
        }
    };
    let look = |spoken: &str, files: Vec<&File>| {
        let names: Vec<String> = files.iter().map(|file| file.stem()).collect();
        let found = of(find(spoken, &names), &files);
        let clear = word_count(spoken) > 1 || found.iter().all(|f| is_name(spoken, &f.stem()));
        Fitting {
            files: found,
            clear,
        }
    };

    let all: Vec<&File> = files.iter().collect();
    let by_name = look(spoken, all);
    let named = |file: &File| is_name(spoken, &file.stem());
    // "The tax document" for a file with just that name.
    if by_name.files.iter().any(named) {
        return by_name;
    }
    if let Some((name, kinds)) = name_and_kinds(spoken, files) {
        let of_kind = files.iter().filter(|file| kinds.contains(&file.kind()));
        let by_kind = look(name, of_kind.collect());
        if !by_kind.files.is_empty() {
            return Fitting {
                // The kind was said too.
                clear: true,
                ..by_kind
            };
        }
    }
    by_name
}

/// "budget spreadsheet", "resume pdf" and "schema.json" as a name and the kinds
/// of file meant.
fn name_and_kinds<'a>(spoken: &'a str, files: &[File]) -> Option<(&'a str, Vec<String>)> {
    let at = spoken.rfind([' ', '.'])?;
    let kind = spoken[at + 1..].to_lowercase();
    let name = spoken[..at].trim_end();
    let name = name.strip_suffix(" dot").unwrap_or(name);
    let known = KINDS.iter().find(|(said, _)| *said == kind);
    let kinds = match known {
        Some((_, kinds)) => kinds.iter().map(|kind| kind.to_string()).collect(),
        None if files.iter().any(|file| file.kind() == kind) => vec![kind],
        None => return None,
    };
    (!name.is_empty()).then_some((name, kinds))
}

struct Listed {
    files: Vec<File>,
    reading: bool,
}

static LISTED: Mutex<Listed> = Mutex::new(Listed {
    files: Vec::new(),
    reading: false,
});
static READ: Condvar = Condvar::new();

fn listed() -> MutexGuard<'static, Listed> {
    LISTED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads the list while a command is being spoken, so that nobody waits for it.
pub fn read_soon(folders: Vec<PathBuf>) {
    let mut listed = listed();
    // One that still hangs is not joined by another.
    if std::mem::replace(&mut listed.reading, true) {
        return;
    }
    drop(listed);
    std::thread::spawn(move || {
        let files = list(&folders, Instant::now() + READS_FOR);
        *self::listed() = Listed {
            files,
            reading: false,
        };
        READ.notify_all();
    });
}

/// The files just read. They are handed over, not kept.
pub fn known() -> Vec<File> {
    let (mut listed, _) = READ
        .wait_timeout_while(listed(), WAITS_FOR, |listed| listed.reading)
        .unwrap_or_else(PoisonError::into_inner);
    std::mem::take(&mut listed.files)
}

/// The files in `folders` and the folders in them, the last changed first.
/// Folders near the top come first when there are too many. What cannot be
/// read is left out, and so are links, which can lead anywhere.
fn list(folders: &[PathBuf], until: Instant) -> Vec<File> {
    let inside_another = |folder: &Path| {
        folders
            .iter()
            .any(|other| other != folder && folder.starts_with(other))
    };
    let mut next: Vec<PathBuf> = folders
        .iter()
        .filter(|folder| !inside_another(folder))
        .cloned()
        .collect();
    let mut files = Vec::new();
    while !next.is_empty() {
        for folder in std::mem::take(&mut next) {
            if files.len() >= MOST_FILES || Instant::now() > until {
                break;
            }
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(about) = entry.metadata() else {
                    continue;
                };
                let name = entry.file_name();
                if about.is_symlink() || hidden(&about) || skipped(&name.to_string_lossy()) {
                    continue;
                }
                if about.is_dir() {
                    next.push(entry.path());
                } else {
                    files.extend(File::new(entry.path(), &about));
                }
            }
        }
        if files.len() >= MOST_FILES || Instant::now() > until {
            break;
        }
    }
    files.truncate(MOST_FILES);
    files.sort_by_key(|file| std::cmp::Reverse(file.changed));
    files
}

/// Kept by programs for themselves, whatever the attributes say.
fn skipped(name: &str) -> bool {
    name.starts_with('.') || name.starts_with("~$") || name == "node_modules"
}

#[cfg(target_os = "windows")]
fn hidden(about: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    about.file_attributes() & HIDDEN_OR_SYSTEM != 0
}

#[cfg(not(target_os = "windows"))]
fn hidden(_about: &Metadata) -> bool {
    false
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn file(path: &str) -> File {
        let path = PathBuf::from(path);
        File {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            folder: String::new(),
            changed: 0,
            path,
        }
    }

    fn found(spoken: &str, names: &[&str]) -> (Vec<String>, bool) {
        let files: Vec<File> = names.iter().map(|name| file(name)).collect();
        let fits = fitting(spoken, &files);
        let names = fits.files.into_iter().map(|file| file.name).collect();
        (names, fits.clear)
    }

    const FILES: &[&str] = &[
        "Household budget 2026.xlsx",
        "Budget talk.pptx",
        "Resume.docx",
        "Resume.pdf",
        "Tax document.pdf",
        "schema.json",
        "schema.sql",
        "Window sizes.txt",
        "Lease agreement final.pdf",
    ];

    #[test]
    fn a_file_as_people_say_it() {
        for (spoken, files, clear) in [
            (
                "budget spreadsheet",
                &["Household budget 2026.xlsx"][..],
                true,
            ),
            ("budget presentation", &["Budget talk.pptx"], true),
            ("lease agreement", &["Lease agreement final.pdf"], true),
            ("resume pdf", &["Resume.pdf"], true),
            ("resume dot pdf", &["Resume.pdf"], true),
            ("resume", &["Resume.docx", "Resume.pdf"], true),
            ("tax document", &["Tax document.pdf"], true),
            ("schema.json", &["schema.json"], true),
            // One word out of its name: asked about, unless a file was asked for.
            ("window", &["Window sizes.txt"], false),
            (
                "budget",
                &["Household budget 2026.xlsx", "Budget talk.pptx"],
                false,
            ),
        ] {
            let files: Vec<String> = files.iter().map(|name| name.to_string()).collect();
            assert_eq!(found(spoken, FILES), (files, clear), "{spoken}");
        }
        for spoken in ["child", "front door", "spreadsheet", "sky pdf", ""] {
            assert!(found(spoken, FILES).0.is_empty(), "{spoken}");
        }
    }

    #[test]
    fn nothing_that_runs_is_opened() {
        for name in [
            "setup.exe",
            "Resume.pdf.exe",
            "run.BAT",
            "tool.ps1",
            "macro.vbs",
            "page.html",
            "app.lnk",
            "site.url",
            "installer.msi",
            "sums.xlsm",
            "code.py",
            "archive.jar",
            "saver.scr",
            "settings.reg",
            "Resume.pdf.",
            "no kind",
        ] {
            assert!(!file(name).opens(), "{name}");
        }
        assert!(file("Resume.PDF").opens());
    }

    #[test]
    fn folders_are_read_as_far_as_they_can_be() {
        let folder = tempfile::tempdir().unwrap();
        let top = folder.path();
        let deep = top.join("2026").join("may");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir(top.join(".git")).unwrap();
        for path in [
            top.join("top.txt"),
            deep.join("deep.txt"),
            top.join("~$top.docx"),
            top.join(".git").join("config.txt"),
        ] {
            std::fs::write(path, "").unwrap();
        }
        let long = Instant::now() + Duration::from_secs(30);
        // One that does not exist, and one inside another, change nothing.
        let folders = [top.join("gone"), deep.clone(), top.to_path_buf()];
        let mut names: Vec<_> = list(&folders, long).into_iter().map(|f| f.name).collect();
        names.sort();
        assert_eq!(names, ["deep.txt", "top.txt"]);
        let deep = &list(&[deep], long)[0];
        assert_eq!(deep.folder, "may");
        assert!(deep.changed > 0);
        // Out of time: it stops, with what it has.
        assert!(list(&folders, Instant::now() - Duration::from_secs(1)).is_empty());
    }
}
