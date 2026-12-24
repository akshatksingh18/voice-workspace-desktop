//! Folders for finished meetings, in `notes.db`: a meeting is in one folder or
//! none. Deleting a folder keeps its meetings.

use std::collections::{HashMap, HashSet};

use anyhow::{anyhow, bail, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::meetings::{clean, default_title, get_meeting};
use super::notes::{export_file_name, unique_file_name, NotesStore};

/// Not migrations, so an older app version can still open the database.
pub const FOLDERS_TABLES: &str = "CREATE TABLE IF NOT EXISTS folders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS meeting_folders (
    meeting_id INTEGER PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
    folder_id INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS meeting_folders_by_folder ON meeting_folders(folder_id);";

const FOLDER_CHARS: usize = 60;

/// Stands for "in no folder" where a list or an export takes a folder.
pub const NO_FOLDER: i64 = 0;

/// How many earlier titles are offered for a new meeting.
const TITLES: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct MeetingFolder {
    pub id: i64,
    pub name: String,
    /// How many meetings are in it.
    pub meetings: i64,
    /// How long they ran together.
    pub ms: i64,
}

/// Every folder, and how many meetings are in none or in the trash.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct MeetingFolders {
    pub folders: Vec<MeetingFolder>,
    pub loose: i64,
    pub trashed: i64,
}

/// A title given to earlier meetings, and the folder the latest filed one of
/// them is in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct MeetingTitle {
    pub title: String,
    pub folder: Option<i64>,
}

impl NotesStore {
    /// Every folder, in alphabetical order.
    pub fn meeting_folders(&self) -> Result<MeetingFolders> {
        self.with(|conn| {
            Ok(MeetingFolders {
                folders: all_folders(conn)?,
                loose: conn.query_row(
                    "SELECT COUNT(*) FROM meetings
                     WHERE id NOT IN (SELECT meeting_id FROM meeting_folders)
                         AND id NOT IN (SELECT meeting_id FROM meeting_trash)",
                    [],
                    |row| row.get(0),
                )?,
                trashed: conn
                    .query_row("SELECT COUNT(*) FROM meeting_trash", [], |row| row.get(0))?,
            })
        })
    }

    /// The titles of earlier meetings, the latest first and each once however
    /// it is capitalised; not those a meeting without a title got.
    pub fn meeting_titles(&self) -> Result<Vec<MeetingTitle>> {
        self.with(|conn| {
            let mut statement = conn.prepare(
                "SELECT m.title, m.started_at, mf.folder_id FROM meetings m
                 LEFT JOIN meeting_folders mf ON mf.meeting_id = m.id
                 WHERE m.id NOT IN (SELECT meeting_id FROM meeting_trash)
                 ORDER BY m.started_at DESC, m.id DESC",
            )?;
            let rows = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<rusqlite::Result<Vec<(String, i64, Option<i64>)>>>()?;
            let mut titles: Vec<MeetingTitle> = Vec::new();
            let mut known: HashMap<String, usize> = HashMap::new();
            for (title, started_at, folder) in rows {
                if title == default_title(started_at) {
                    continue;
                }
                let at = *known.entry(title.to_lowercase()).or_insert_with(|| {
                    titles.push(MeetingTitle {
                        title,
                        folder: None,
                    });
                    titles.len() - 1
                });
                titles[at].folder = titles[at].folder.or(folder);
            }
            titles.truncate(TITLES);
            Ok(titles)
        })
    }

    /// Makes a folder. A name already in use gives that folder instead.
    pub fn create_meeting_folder(&self, name: &str) -> Result<MeetingFolder> {
        self.with(|conn| {
            let name = folder_name(name)?;
            if let Some(known) = named(conn, &name)? {
                return Ok(known);
            }
            conn.execute("INSERT INTO folders (name) VALUES (?1)", [&name])?;
            Ok(MeetingFolder {
                id: conn.last_insert_rowid(),
                name,
                meetings: 0,
                ms: 0,
            })
        })
    }

    /// Renames a folder; returns its name as saved.
    pub fn rename_meeting_folder(&self, id: i64, name: &str) -> Result<String> {
        self.with(|conn| {
            let name = folder_name(name)?;
            if named(conn, &name)?.is_some_and(|other| other.id != id) {
                bail!("There is already a folder called “{name}”");
            }
            if conn.execute(
                "UPDATE folders SET name = ?2 WHERE id = ?1",
                params![id, name],
            )? == 0
            {
                return Err(no_folder(id));
            }
            Ok(name)
        })
    }

    /// Deletes a folder; its meetings stay, in no folder.
    pub fn delete_meeting_folder(&self, id: i64) -> Result<()> {
        self.with(|conn| {
            if conn.execute("DELETE FROM folders WHERE id = ?1", [id])? == 0 {
                return Err(no_folder(id));
            }
            Ok(())
        })
    }

    /// Moves meetings into `folder`, or out of any with `None`; all of them or,
    /// if one cannot be moved, none.
    pub fn file_meetings(&self, ids: &[i64], folder: Option<i64>) -> Result<()> {
        self.with(|conn| {
            let tx = conn.transaction()?;
            if let Some(folder) = folder {
                let known: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM folders WHERE id = ?1)",
                    [folder],
                    |row| row.get(0),
                )?;
                if !known {
                    return Err(no_folder(folder));
                }
            }
            for id in ids {
                get_meeting(&tx, *id)?;
                match folder {
                    Some(folder) => tx.execute(
                        "INSERT INTO meeting_folders (meeting_id, folder_id) VALUES (?1, ?2)
                         ON CONFLICT (meeting_id) DO UPDATE SET folder_id = excluded.folder_id",
                        params![id, folder],
                    )?,
                    None => {
                        tx.execute("DELETE FROM meeting_folders WHERE meeting_id = ?1", [id])?
                    }
                };
            }
            tx.commit()?;
            Ok(())
        })
    }
}

/// The folder a meeting is in.
pub(super) fn folder_of(conn: &Connection, meeting_id: i64) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT folder_id FROM meeting_folders WHERE meeting_id = ?1",
            [meeting_id],
            |row| row.get(0),
        )
        .optional()?)
}

/// The name each folder has in an export: safe as a file name, and its own.
pub(super) fn folder_names_on_disk(conn: &Connection) -> Result<HashMap<i64, String>> {
    let mut folders = all_folders(conn)?;
    folders.sort_by_key(|folder| folder.id);
    let mut used = HashSet::new();
    Ok(folders
        .into_iter()
        .map(|folder| {
            let file = unique_file_name(&export_file_name(&folder.name), &mut used);
            let name = file.strip_suffix(".md").unwrap_or(&file).to_string();
            (folder.id, name)
        })
        .collect())
}

fn all_folders(conn: &Connection) -> Result<Vec<MeetingFolder>> {
    let mut folders = conn
        .prepare(
            "SELECT f.id, f.name, COUNT(m.id), COALESCE(SUM(MAX(0, m.ended_at - m.started_at)), 0)
             FROM folders f LEFT JOIN meeting_folders mf ON mf.folder_id = f.id
             LEFT JOIN meetings m ON m.id = mf.meeting_id
                 AND m.id NOT IN (SELECT meeting_id FROM meeting_trash)
             GROUP BY f.id",
        )?
        .query_map([], |row| {
            Ok(MeetingFolder {
                id: row.get(0)?,
                name: row.get(1)?,
                meetings: row.get(2)?,
                ms: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    folders.sort_by_cached_key(|folder| (folder.name.to_lowercase(), folder.id));
    Ok(folders)
}

/// The folder with this name, however it is capitalised.
fn named(conn: &Connection, name: &str) -> Result<Option<MeetingFolder>> {
    let name = name.to_lowercase();
    Ok(all_folders(conn)?
        .into_iter()
        .find(|folder| folder.name.to_lowercase() == name))
}

fn folder_name(name: &str) -> Result<String> {
    let name = clean(name, FOLDER_CHARS);
    if name.is_empty() {
        bail!("A folder needs a name");
    }
    Ok(name)
}

fn no_folder(id: i64) -> anyhow::Error {
    anyhow!("Folder {id} not found")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting::blocks::Source;
    use std::path::PathBuf;

    fn store() -> NotesStore {
        NotesStore::new(PathBuf::from(":memory:"))
    }

    fn meeting(store: &NotesStore, title: &str) -> i64 {
        let id = store.start_meeting(title, &[Source::Mic], "").unwrap().id;
        store.end_meeting(id, &[], None).unwrap();
        id
    }

    fn titles(store: &NotesStore, search: Option<&str>, folder: Option<i64>) -> Vec<String> {
        store
            .list_meetings(search, None, folder, None, 0, 10)
            .unwrap()
            .meetings
            .into_iter()
            .map(|m| m.title)
            .collect()
    }

    #[test]
    fn folders_are_made_renamed_and_listed_with_their_counts() {
        let store = store();
        let team = store.create_meeting_folder("  Team \n sync ").unwrap();
        assert_eq!((team.name.as_str(), team.meetings), ("Team sync", 0));
        let clients = store.create_meeting_folder("clients").unwrap();
        // The same name, however it is written, is the same folder.
        assert_eq!(store.create_meeting_folder("CLIENTS").unwrap(), clients);
        assert!(store.create_meeting_folder("  ").is_err());

        let plan = meeting(&store, "Plan");
        store.file_meetings(&[plan], Some(team.id)).unwrap();
        let listed = |store: &NotesStore| {
            store
                .meeting_folders()
                .unwrap()
                .folders
                .into_iter()
                .map(|f| (f.name, f.meetings))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            listed(&store),
            [("clients".to_string(), 0), ("Team sync".to_string(), 1)]
        );

        assert!(store
            .rename_meeting_folder(clients.id, "team SYNC")
            .is_err());
        assert!(store.rename_meeting_folder(clients.id, "").is_err());
        assert!(store.rename_meeting_folder(99, "Other").is_err());
        // Its own name in other capitals is fine.
        assert_eq!(
            store.rename_meeting_folder(clients.id, "Clients").unwrap(),
            "Clients"
        );
        assert_eq!(listed(&store)[0].0, "Clients");
    }

    #[test]
    fn a_meeting_is_in_one_folder_and_found_there() {
        let store = store();
        let plan = meeting(&store, "Plan");
        let chat = meeting(&store, "Chat");
        let work = store.create_meeting_folder("Work").unwrap().id;
        let home = store.create_meeting_folder("Home").unwrap().id;
        assert_eq!(store.meeting_folders().unwrap().loose, 2);
        store.file_meetings(&[plan], Some(home)).unwrap();
        store.file_meetings(&[plan], Some(work)).unwrap();
        assert!(store.file_meetings(&[plan], Some(99)).is_err());
        // One that is gone moves none of them.
        assert!(store.file_meetings(&[chat, 99], Some(work)).is_err());
        assert_eq!(store.meeting_folders().unwrap().loose, 1);
        assert_eq!(titles(&store, None, Some(NO_FOLDER)), ["Chat"]);
        assert!(titles(&store, Some("plan"), Some(NO_FOLDER)).is_empty());
        assert_eq!(
            titles(&store, Some("chat unheard"), Some(NO_FOLDER)),
            ["Chat"]
        );

        assert_eq!(titles(&store, None, Some(work)), ["Plan"]);
        assert!(titles(&store, None, Some(home)).is_empty());
        assert_eq!(titles(&store, None, None).len(), 2);
        assert_eq!(titles(&store, Some("plan"), Some(work)), ["Plan"]);
        assert!(titles(&store, Some("chat"), Some(work)).is_empty());
        // No meeting has every word: the closest ones, still in the folder.
        assert_eq!(titles(&store, Some("plan unheard"), Some(work)), ["Plan"]);
        assert!(titles(&store, Some("plan unheard"), Some(home)).is_empty());

        assert_eq!(store.meeting_transcript(plan).unwrap().folder, Some(work));
        assert_eq!(store.meeting_transcript(chat).unwrap().folder, None);
        let all = store
            .list_meetings(None, None, None, None, 0, 10)
            .unwrap()
            .meetings;
        let folder = |id| all.iter().find(|m| m.id == id).unwrap().folder;
        assert_eq!((folder(plan), folder(chat)), (Some(work), None));

        store.file_meetings(&[plan, chat], None).unwrap();
        assert!(titles(&store, None, Some(work)).is_empty());
        store.file_meetings(&[plan, chat], Some(work)).unwrap();
        assert_eq!(titles(&store, None, Some(work)).len(), 2);
    }

    #[test]
    fn earlier_titles_bring_their_folder() {
        let store = store();
        let work = store.create_meeting_folder("Work").unwrap().id;
        let old = meeting(&store, "Weekly sync");
        meeting(&store, "Chat");
        meeting(&store, "");
        meeting(&store, "weekly SYNC");
        let listed = |store: &NotesStore| {
            store
                .meeting_titles()
                .unwrap()
                .into_iter()
                .map(|t| (t.title, t.folder))
                .collect::<Vec<_>>()
        };
        store.file_meetings(&[old], Some(work)).unwrap();
        assert_eq!(
            listed(&store),
            [
                ("weekly SYNC".to_string(), Some(work)),
                ("Chat".to_string(), None)
            ]
        );
        store.delete_meeting_folder(work).unwrap();
        assert_eq!(listed(&store)[0].1, None);
    }

    #[test]
    fn deleting_a_folder_keeps_its_meetings_and_the_other_way_round() {
        let store = store();
        let plan = meeting(&store, "Plan");
        let chat = meeting(&store, "Chat");
        let work = store.create_meeting_folder("Work").unwrap().id;
        store.file_meetings(&[plan, chat], Some(work)).unwrap();

        store.delete_meeting(chat).unwrap();
        assert_eq!(store.meeting_folders().unwrap().folders[0].meetings, 1);
        store.delete_meeting_folder(work).unwrap();
        assert!(store.delete_meeting_folder(work).is_err());
        assert!(store.meeting_folders().unwrap().folders.is_empty());
        assert_eq!(titles(&store, None, None), ["Plan"]);
        assert_eq!(store.meeting_transcript(plan).unwrap().folder, None);
        // A new folder never takes over the old one's meetings.
        let new = store.create_meeting_folder("Work").unwrap().id;
        assert!(titles(&store, None, Some(new)).is_empty());
    }

    #[test]
    fn exports_each_folder_into_its_own() {
        let store = store();
        let dir = std::env::temp_dir().join(format!("vw-folders-{}", std::process::id()));
        let plan = meeting(&store, "Plan");
        meeting(&store, "Chat");
        // Two names that are one on disk stay apart.
        let first = store.create_meeting_folder("A/B").unwrap().id;
        let second = store.create_meeting_folder("A:B").unwrap().id;
        store.file_meetings(&[plan], Some(first)).unwrap();
        let other = meeting(&store, "Plan");
        store.file_meetings(&[other], Some(second)).unwrap();

        let files = |dir: &std::path::Path| {
            let mut names: Vec<String> = std::fs::read_dir(dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_eq!(
                store.export_all_meetings(&dir, Some(first), None).unwrap(),
                1
            );
            assert_eq!(files(&dir), ["A B"]);
            assert_eq!(store.export_all_meetings(&dir, None, None).unwrap(), 3);
            let found = files(&dir);
            assert_eq!(found.len(), 3);
            assert!(found.iter().any(|name| name.ends_with(" Chat.md")));
            assert_eq!(
                store
                    .export_all_meetings(&dir, Some(NO_FOLDER), None)
                    .unwrap(),
                1
            );
            assert!(files(&dir.join("A B"))[0].ends_with(" Plan.md"));
            assert!(files(&dir.join("A B (2)"))[0].ends_with(" Plan.md"));
        }));
        let _ = std::fs::remove_dir_all(&dir);
        outcome.unwrap();
    }
}
