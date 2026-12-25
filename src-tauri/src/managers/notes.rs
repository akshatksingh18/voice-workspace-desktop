//! Personal notes: the local store behind the notes inbox.
//!
//! Notes live in their own `notes.db`, not `history.db`: released builds refuse
//! a history database whose `user_version` is higher than they know, and notes
//! will need migrations. Nothing here runs until a note is first read or
//! written, so a damaged notes database cannot stop the app or dictation.
//!
//! A note's body holds only what the user typed or explicitly dictated into it.
//! Each dictation is also kept on its own, as transcribed and as inserted, so an
//! edit or a bad cleanup never loses what was said. Meeting transcripts have
//! their own tables in the same database (`meetings.rs`) and never land in the
//! body.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use rusqlite_migration::{Migrations, M};
use serde::{Deserialize, Serialize};
use specta::Type;

/// Tags are stored one per line. `AUTOINCREMENT` keeps a late autosave of a
/// deleted note from landing in a newer note that reused its id.
static MIGRATIONS: &[M] = &[
    M::up(
        "CREATE TABLE notes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL DEFAULT '',
        body TEXT NOT NULL DEFAULT '',
        tags TEXT NOT NULL DEFAULT '',
        meeting_id INTEGER,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        revision INTEGER NOT NULL DEFAULT 1,
        deleted_at INTEGER
    );
    CREATE TABLE note_dictations (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
        raw_text TEXT NOT NULL,
        inserted_text TEXT NOT NULL,
        created_at INTEGER NOT NULL
    );
    CREATE INDEX note_dictations_note ON note_dictations(note_id);
    CREATE VIRTUAL TABLE notes_fts USING fts5(
        title, body, tags,
        content='notes', content_rowid='id',
        tokenize='unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER notes_fts_insert AFTER INSERT ON notes BEGIN
        INSERT INTO notes_fts(rowid, title, body, tags)
        VALUES (new.id, new.title, new.body, new.tags);
    END;
    CREATE TRIGGER notes_fts_delete AFTER DELETE ON notes BEGIN
        INSERT INTO notes_fts(notes_fts, rowid, title, body, tags)
        VALUES ('delete', old.id, old.title, old.body, old.tags);
    END;
    CREATE TRIGGER notes_fts_update AFTER UPDATE OF title, body, tags ON notes BEGIN
        INSERT INTO notes_fts(notes_fts, rowid, title, body, tags)
        VALUES ('delete', old.id, old.title, old.body, old.tags);
        INSERT INTO notes_fts(rowid, title, body, tags)
        VALUES (new.id, new.title, new.body, new.tags);
    END;",
    ),
    M::up(super::meetings::MEETINGS_MIGRATION),
];

/// The pinned notes. Not a migration, so an older app version can still open
/// the database.
const PINS_TABLE: &str = "CREATE TABLE IF NOT EXISTS note_pins (
    note_id INTEGER PRIMARY KEY REFERENCES notes(id) ON DELETE CASCADE
);";
const PINNED: &str = "EXISTS (SELECT 1 FROM note_pins p WHERE p.note_id = n.id) AS pinned";

const TRASHED_NOTES: &str = "SELECT COUNT(*) FROM notes WHERE deleted_at IS NOT NULL";

const PREVIEW_CHARS: usize = 160;
const MAX_LIST: u32 = 200;
const MAX_FILE_STEM_CHARS: usize = 80;

/// The folder "Export all" writes into, inside the folder the user picks, so
/// it never replaces anyone else's files.
pub const EXPORT_FOLDER: &str = "Voice Workspace notes";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub meeting_id: Option<i64>,
    /// Milliseconds since the Unix epoch, as are the other times.
    pub created_at: i64,
    pub updated_at: i64,
    /// Goes up by one with every change; a save names the one it was based on.
    pub revision: i64,
    /// When the note was moved to the trash.
    pub deleted_at: Option<i64>,
}

/// A note as the inbox lists it: the start of its body, or the part that
/// matched the search.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct NoteSummary {
    pub id: i64,
    pub title: String,
    pub preview: String,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    /// Kept at the top of the inbox.
    pub pinned: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct NotePage {
    pub notes: Vec<NoteSummary>,
    pub has_more: bool,
}

/// Which notes to list: pinned ones first, then the newest change (best match
/// first when searching).
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
pub struct NoteFilter {
    /// Every word must appear in the title, body or tags; the start of a word
    /// is enough.
    pub search: Option<String>,
    pub tag: Option<String>,
    /// List the trash instead of the inbox.
    pub trash: bool,
}

/// What a save did. A conflict changes nothing and returns the stored note.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum NoteSave {
    Saved { note: Note },
    Conflict { current: Note },
}

/// One dictation into a note: the text as transcribed, before any cleanup, and
/// as inserted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct NoteDictation {
    pub id: i64,
    pub note_id: i64,
    pub raw_text: String,
    pub inserted_text: String,
    pub created_at: i64,
}

/// What one retention pass removed (counts only; no text is logged).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Removed {
    pub meetings: usize,
    pub notes_trashed: usize,
    pub notes_deleted: usize,
}

/// The only writer to `notes.db`.
pub struct NotesStore {
    db_path: PathBuf,
    conn: Mutex<Option<Connection>>,
}

impl NotesStore {
    pub fn new(db_path: PathBuf) -> Self {
        Self {
            db_path,
            conn: Mutex::new(None),
        }
    }

    /// Runs `work` on the one connection, opening and migrating the database
    /// on first use. A failed open is retried by the next call.
    pub(super) fn with<T>(&self, work: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut slot = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            *slot = Some(Self::open(&self.db_path).context("Could not open the notes database")?);
        }
        work(slot.as_mut().expect("opened above"))
    }

    fn open(path: &Path) -> Result<Connection> {
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        // Deleted notes and meetings are overwritten in the file, not only
        // unlinked, so their text cannot be read back from free pages.
        conn.pragma_update(None, "secure_delete", true)?;
        Migrations::new(MIGRATIONS.to_vec()).to_latest(&mut conn)?;
        forget_deleted_words(&mut conn)?;
        conn.execute_batch(PINS_TABLE)?;
        conn.execute_batch(super::meetings::TAGS_TABLE)?;
        conn.execute_batch(super::meetings::MARKS_TABLE)?;
        conn.execute_batch(super::meeting_folders::FOLDERS_TABLES)?;
        conn.execute_batch(super::meeting_trash::TRASH_TABLE)?;
        Ok(conn)
    }

    pub fn create(&self, title: &str, body: &str, tags: &[String]) -> Result<Note> {
        self.with(|conn| {
            let now = now_ms();
            conn.execute(
                "INSERT INTO notes (title, body, tags, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)",
                params![clean_title(title), body, join_tags(tags), now],
            )?;
            get(conn, conn.last_insert_rowid())
        })
    }

    pub fn get(&self, id: i64) -> Result<Note> {
        self.with(|conn| get(conn, id))
    }

    /// The most recently changed note with this title outside the trash; a new
    /// empty one if there is none. Quick notes collect here.
    pub fn find_or_create(&self, title: &str) -> Result<Note> {
        let title = clean_title(title);
        self.with(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let found: Option<i64> = tx
                .query_row(
                    "SELECT id FROM notes WHERE title = ?1 AND deleted_at IS NULL
                     ORDER BY updated_at DESC, id DESC LIMIT 1",
                    params![title],
                    |row| row.get(0),
                )
                .optional()?;
            let id = match found {
                Some(id) => id,
                None => {
                    let now = now_ms();
                    tx.execute(
                        "INSERT INTO notes (title, body, tags, created_at, updated_at)
                         VALUES (?1, '', '', ?2, ?2)",
                        params![title, now],
                    )?;
                    tx.last_insert_rowid()
                }
            };
            let note = get(&tx, id)?;
            tx.commit()?;
            Ok(note)
        })
    }

    /// The notes whose title `is_meant`, the last changed first.
    pub fn titled(&self, is_meant: fn(&str) -> bool) -> Result<Vec<Note>> {
        self.with(|conn| {
            let titles = conn
                .prepare(
                    "SELECT id, title FROM notes WHERE deleted_at IS NULL
                     ORDER BY updated_at DESC, id DESC",
                )?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<Vec<(i64, String)>>>()?;
            let meant = titles.iter().filter(|(_, title)| is_meant(title));
            meant.map(|(id, _)| get(conn, *id)).collect()
        })
    }

    /// Changes the text as it stands now, whoever saved it last.
    pub fn change_body(&self, id: i64, change: &dyn Fn(&str) -> String) -> Result<Note> {
        self.with(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let body = change(&get_editable(&tx, id)?.body);
            tx.execute(
                "UPDATE notes SET body = ?2, updated_at = ?3, revision = revision + 1
                 WHERE id = ?1",
                params![id, body, now_ms()],
            )?;
            let note = get(&tx, id)?;
            tx.commit()?;
            Ok(note)
        })
    }

    /// Autosave. Saves only over the revision the editor started from, so a
    /// late save can never undo a dictation or another window's edit.
    pub fn save(
        &self,
        id: i64,
        base_revision: i64,
        title: &str,
        body: &str,
        tags: &[String],
    ) -> Result<NoteSave> {
        self.with(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let current = get_editable(&tx, id)?;
            let title = clean_title(title);
            let tags = join_tags(tags);
            let unchanged =
                current.title == title && current.body == body && join_tags(&current.tags) == tags;
            if unchanged {
                return Ok(NoteSave::Saved { note: current });
            }
            if current.revision != base_revision {
                return Ok(NoteSave::Conflict { current });
            }
            tx.execute(
                "UPDATE notes SET title = ?2, body = ?3, tags = ?4, updated_at = ?5,
                     revision = revision + 1
                 WHERE id = ?1",
                params![id, title, body, tags, now_ms()],
            )?;
            let note = get(&tx, id)?;
            tx.commit()?;
            Ok(NoteSave::Saved { note })
        })
    }

    /// Adds dictated text at the end of the note, on a line of its own, and
    /// keeps it as transcribed too. Both happen or neither does.
    pub fn append_dictation(&self, id: i64, raw_text: &str, text: &str) -> Result<Note> {
        let text = text.trim();
        if text.is_empty() {
            bail!("The dictation is empty");
        }
        self.with(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut body = get_editable(&tx, id)?.body;
            if !body.is_empty() && !body.ends_with('\n') {
                body.push('\n');
            }
            body.push_str(text);
            let now = now_ms();
            tx.execute(
                "INSERT INTO note_dictations (note_id, raw_text, inserted_text, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, raw_text, text, now],
            )?;
            tx.execute(
                "UPDATE notes SET body = ?2, updated_at = ?3, revision = revision + 1
                 WHERE id = ?1",
                params![id, body, now],
            )?;
            let note = get(&tx, id)?;
            tx.commit()?;
            Ok(note)
        })
    }

    /// Every dictation into the note, newest first.
    pub fn dictations(&self, note_id: i64) -> Result<Vec<NoteDictation>> {
        self.with(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, note_id, raw_text, inserted_text, created_at FROM note_dictations
                 WHERE note_id = ?1 ORDER BY id DESC",
            )?;
            let rows = stmt.query_map([note_id], |row| {
                Ok(NoteDictation {
                    id: row.get("id")?,
                    note_id: row.get("note_id")?,
                    raw_text: row.get("raw_text")?,
                    inserted_text: row.get("inserted_text")?,
                    created_at: row.get("created_at")?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub fn list(&self, filter: &NoteFilter, offset: u32, limit: u32) -> Result<NotePage> {
        let limit = limit.clamp(1, MAX_LIST);
        let query = filter.search.as_deref().unwrap_or("").trim();
        let tag = filter.tag.as_deref().map(clean_tag).unwrap_or_default();
        let condition = "(n.deleted_at IS NOT NULL) = ?1
             AND (?2 = '' OR instr(char(10) || n.tags || char(10), char(10) || ?2 || char(10)) > 0)";
        self.with(|conn| {
            let mut notes: Vec<NoteSummary> = if query.is_empty() {
                let mut stmt = conn.prepare(&format!(
                    "SELECT n.id, n.title, substr(n.body, 1, 1000) AS preview, n.tags,
                         n.created_at, n.updated_at, {PINNED}
                     FROM notes n WHERE {condition}
                     ORDER BY pinned DESC, n.updated_at DESC, n.id DESC LIMIT ?3 OFFSET ?4"
                ))?;
                let rows =
                    stmt.query_map(params![filter.trash, tag, limit + 1, offset], map_summary)?;
                rows.collect::<rusqlite::Result<_>>()?
            } else {
                let Some(query) = fts_query(query) else {
                    return Ok(NotePage {
                        notes: Vec::new(),
                        has_more: false,
                    });
                };
                // With no note that has every word, any of them will do.
                let every: bool = conn.query_row(
                    &format!(
                        "SELECT EXISTS(SELECT 1 FROM notes_fts
                         JOIN notes n ON n.id = notes_fts.rowid
                         WHERE notes_fts MATCH ?3 AND {condition})"
                    ),
                    params![filter.trash, tag, query],
                    |row| row.get(0),
                )?;
                let query = if every {
                    query
                } else {
                    let words = telling_words(filter.search.as_deref().unwrap_or(""));
                    if words.is_empty() {
                        query
                    } else {
                        words.join(" OR ")
                    }
                };
                let mut stmt = conn.prepare(&format!(
                    "SELECT n.id, n.title, snippet(notes_fts, 1, '', '', '…', 24) AS preview,
                         n.tags, n.created_at, n.updated_at, {PINNED}
                     FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid
                     WHERE notes_fts MATCH ?5 AND {condition}
                     ORDER BY bm25(notes_fts, 4.0, 1.0, 2.0), n.updated_at DESC, n.id DESC
                     LIMIT ?3 OFFSET ?4"
                ))?;
                let rows = stmt.query_map(
                    params![filter.trash, tag, limit + 1, offset, query],
                    map_summary,
                )?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            let has_more = notes.len() > limit as usize;
            notes.truncate(limit as usize);
            Ok(NotePage { notes, has_more })
        })
    }

    /// Every tag in the inbox, alphabetically.
    pub fn tags(&self) -> Result<Vec<String>> {
        self.with(|conn| {
            every_tag(
                conn,
                "SELECT tags FROM notes WHERE deleted_at IS NULL AND tags <> ''",
            )
        })
    }

    /// Moves the note to the trash, from which `restore` brings it back, and
    /// says whether it was pinned: in the trash it no longer is.
    pub fn trash(&self, id: i64) -> Result<bool> {
        self.set_deleted(id, Some(now_ms()))
    }

    pub fn restore(&self, id: i64) -> Result<()> {
        self.set_deleted(id, None).map(|_| ())
    }

    /// Whether a pin was taken off.
    fn set_deleted(&self, id: i64, deleted_at: Option<i64>) -> Result<bool> {
        self.with(|conn| {
            let tx = conn.transaction()?;
            let changed = tx.execute(
                "UPDATE notes SET deleted_at = ?2, revision = revision + 1 WHERE id = ?1",
                params![id, deleted_at],
            )?;
            if changed == 0 {
                return Err(not_found(id));
            }
            let unpinned = deleted_at.is_some()
                && tx.execute("DELETE FROM note_pins WHERE note_id = ?1", [id])? > 0;
            tx.commit()?;
            Ok(unpinned)
        })
    }

    /// Keeps a note at the top of the inbox, or lets it go. Not a change of
    /// the note, so an open editor's next save still fits.
    pub fn pin(&self, id: i64, pinned: bool) -> Result<()> {
        self.with(|conn| {
            get_editable(conn, id)?;
            conn.execute(
                if pinned {
                    "INSERT OR IGNORE INTO note_pins (note_id) VALUES (?1)"
                } else {
                    "DELETE FROM note_pins WHERE note_id = ?1"
                },
                [id],
            )?;
            Ok(())
        })
    }

    /// The user's own notes in a meeting, oldest first, without the trash.
    /// There is normally one; a restored one can make it two.
    pub fn meeting_notes(&self, meeting_id: i64) -> Result<Vec<Note>> {
        self.with(|conn| {
            let ids = conn
                .prepare(
                    "SELECT id FROM notes WHERE meeting_id = ?1 AND deleted_at IS NULL ORDER BY id",
                )?
                .query_map([meeting_id], |row| row.get::<_, i64>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            ids.into_iter().map(|id| get(conn, id)).collect()
        })
    }

    pub fn create_meeting_note(
        &self,
        meeting_id: i64,
        title: &str,
        body: &str,
        tags: &[String],
    ) -> Result<Note> {
        self.with(|conn| {
            let tx = conn.transaction()?;
            let now = now_ms();
            tx.execute(
                "INSERT INTO notes (title, body, tags, meeting_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![clean_title(title), body, join_tags(tags), meeting_id, now],
            )?;
            let note = get(&tx, tx.last_insert_rowid())?;
            tx.commit()?;
            Ok(note)
        })
    }

    /// Deletes a note in the trash for good, with its dictations.
    pub fn delete_forever(&self, id: i64) -> Result<()> {
        self.with(|conn| {
            let deleted = conn.execute(
                "DELETE FROM notes WHERE id = ?1 AND deleted_at IS NOT NULL",
                [id],
            )?;
            if deleted == 0 {
                bail!("Note {id} is not in the trash");
            }
            Ok(())
        })
    }

    pub fn count_trash(&self) -> Result<u32> {
        self.with(|conn| Ok(conn.query_row(TRASHED_NOTES, [], |row| row.get(0))?))
    }

    /// Deletes every note in the trash for good, with its dictations, unless
    /// there are not `expected` of them; whether it did.
    pub fn empty_trash(&self, expected: u32) -> Result<bool> {
        self.with(|conn| {
            let tx = conn.transaction()?;
            if tx.query_row(TRASHED_NOTES, [], |row| row.get::<_, u32>(0))? != expected {
                return Ok(false);
            }
            tx.execute("DELETE FROM notes WHERE deleted_at IS NOT NULL", [])?;
            tx.commit()?;
            Ok(true)
        })
    }

    /// Applies the "keep for" settings at `now`: finished meetings that ended
    /// more than `meetings` days ago are deleted, notes unchanged for `notes`
    /// days go to the trash (pinned ones stay), and notes and meetings in the
    /// trash for `trash` days are deleted for good. `None` keeps them forever.
    pub fn apply_retention(
        &self,
        now: i64,
        meetings: Option<i64>,
        notes: Option<i64>,
        trash: Option<i64>,
    ) -> Result<Removed> {
        let before = |days: i64| now - days * 24 * 60 * 60 * 1000;
        self.with(|conn| {
            let tx = conn.transaction()?;
            let mut removed = Removed::default();
            if let Some(days) = trash {
                removed.notes_deleted = tx.execute(
                    "DELETE FROM notes WHERE deleted_at IS NOT NULL AND deleted_at < ?1",
                    [before(days)],
                )?;
                removed.meetings = tx.execute(
                    "DELETE FROM meetings WHERE id IN
                         (SELECT meeting_id FROM meeting_trash WHERE deleted_at < ?1)",
                    [before(days)],
                )?;
            }
            if let Some(days) = notes {
                removed.notes_trashed = tx.execute(
                    "UPDATE notes SET deleted_at = ?2, revision = revision + 1
                     WHERE deleted_at IS NULL AND updated_at < ?1
                         AND id NOT IN (SELECT note_id FROM note_pins)",
                    params![before(days), now],
                )?;
            }
            if let Some(days) = meetings {
                removed.meetings += tx.execute(
                    "DELETE FROM meetings WHERE ended_at IS NOT NULL AND ended_at < ?1",
                    [before(days)],
                )?;
            }
            tx.commit()?;
            Ok(removed)
        })
    }

    /// Writes the note as Markdown. The file is complete or untouched.
    pub fn export_markdown(&self, id: i64, path: &Path) -> Result<()> {
        let note = self.get(id)?;
        write_atomically(path, &to_markdown(&note))
    }

    /// Writes every note outside the trash into `folder` as Markdown, one file
    /// per note named after its title (or its first words). A file with the
    /// same name is replaced, so exporting again updates the copies; nothing
    /// else in the folder is touched. Returns how many notes were written.
    pub fn export_all(&self, folder: &Path) -> Result<usize> {
        let notes = self.with(|conn| {
            let mut stmt = conn
                .prepare("SELECT id FROM notes WHERE deleted_at IS NULL ORDER BY created_at, id")?;
            let ids = stmt
                .query_map([], |row| row.get::<_, i64>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            ids.into_iter()
                .map(|id| get(conn, id))
                .collect::<Result<Vec<_>>>()
        })?;
        fs::create_dir_all(folder).context("Could not create the export folder")?;
        let mut used = HashSet::new();
        for note in &notes {
            let name = if note.title.is_empty() {
                note.body
                    .lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("")
            } else {
                note.title.as_str()
            };
            let file_name = unique_file_name(&export_file_name(name), &mut used);
            write_atomically(&folder.join(file_name), &to_markdown(note))?;
        }
        Ok(notes.len())
    }
}

/// Writes through a temporary file, so a failed write never leaves half a note.
pub(super) fn write_atomically(path: &Path, contents: &str) -> Result<()> {
    let file_name = path
        .file_name()
        .ok_or_else(|| anyhow!("The export path has no file name"))?;
    let mut temp_name = file_name.to_os_string();
    temp_name.push(format!(".{}.tmp", std::process::id()));
    let temp = path.with_file_name(temp_name);
    let written = fs::write(&temp, contents).and_then(|()| fs::rename(&temp, path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written.context("Could not write the file")
}

/// "Plan.md", then "Plan (2).md", … ignoring case, as Windows does.
pub(super) fn unique_file_name(name: &str, used: &mut HashSet<String>) -> String {
    let stem = name.strip_suffix(".md").unwrap_or(name);
    let mut candidate = name.to_string();
    let mut n = 2;
    while !used.insert(candidate.to_lowercase()) {
        candidate = format!("{stem} ({n}).md");
        n += 1;
    }
    candidate
}

pub(crate) fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

fn not_found(id: i64) -> anyhow::Error {
    anyhow!("Note {id} not found")
}

fn get(conn: &Connection, id: i64) -> Result<Note> {
    conn.query_row(
        "SELECT id, title, body, tags, meeting_id, created_at, updated_at, revision, deleted_at
         FROM notes WHERE id = ?1",
        [id],
        |row| {
            Ok(Note {
                id: row.get("id")?,
                title: row.get("title")?,
                body: row.get("body")?,
                tags: split_tags(&row.get::<_, String>("tags")?),
                meeting_id: row.get("meeting_id")?,
                created_at: row.get("created_at")?,
                updated_at: row.get("updated_at")?,
                revision: row.get("revision")?,
                deleted_at: row.get("deleted_at")?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| not_found(id))
}

fn get_editable(conn: &Connection, id: i64) -> Result<Note> {
    let note = get(conn, id)?;
    if note.deleted_at.is_some() {
        bail!("Note {id} is in the trash");
    }
    Ok(note)
}

fn map_summary(row: &Row<'_>) -> rusqlite::Result<NoteSummary> {
    let text: String = row.get("preview")?;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut preview: String = line.chars().take(PREVIEW_CHARS).collect();
    if preview.len() < line.len() {
        preview.push('…');
    }
    Ok(NoteSummary {
        id: row.get("id")?,
        title: row.get("title")?,
        preview,
        tags: split_tags(&row.get::<_, String>("tags")?),
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        pinned: row.get("pinned")?,
    })
}

/// A title is one line.
fn clean_title(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_tag(tag: &str) -> String {
    clean_title(tag.trim().trim_start_matches('#'))
}

/// The stored form: cleaned, one per line, the first spelling of each kept.
pub(super) fn join_tags(tags: &[String]) -> String {
    let mut kept: Vec<String> = Vec::new();
    for tag in tags.iter().map(|tag| clean_tag(tag)) {
        let known = kept.iter().any(|k| k.to_lowercase() == tag.to_lowercase());
        if !tag.is_empty() && !known {
            kept.push(tag);
        }
    }
    kept.join("\n")
}

pub(super) fn split_tags(tags: &str) -> Vec<String> {
    tags.lines().map(str::to_string).collect()
}

/// Each tag once, in alphabetical order, from a query for stored tags.
pub(super) fn every_tag(conn: &Connection, query: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(query)?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut tags = Vec::new();
    for row in rows {
        tags.extend(split_tags(&row?));
    }
    tags.sort_by_cached_key(|tag| (tag.to_lowercase(), tag.clone()));
    tags.dedup();
    Ok(tags)
}

/// The search as an FTS5 query: each word quoted, so nothing the user types is
/// query syntax, and matched as a prefix. `None` when there is no word in it.
pub(super) fn fts_query(search: &str) -> Option<String> {
    let words: Vec<String> = search
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .map(quoted_prefix)
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn quoted_prefix(word: &str) -> String {
    format!("\"{}\"*", word.replace('"', "\"\"").replace('\0', ""))
}

/// Words that say nothing about what is searched for.
const PLAIN_WORDS: &[&str] = &[
    "about", "and", "are", "but", "did", "for", "from", "had", "has", "have", "how", "not", "our",
    "said", "that", "the", "their", "they", "this", "was", "were", "what", "when", "where", "who",
    "why", "will", "with", "you", "your",
];

/// The search's telling words, each as an FTS5 query of its own, for a search
/// that nothing matches as a whole. At most eight.
pub(super) fn telling_words(search: &str) -> Vec<String> {
    search
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| word.chars().count() >= 3)
        .filter(|word| !PLAIN_WORDS.contains(&word.to_lowercase().as_str()))
        .map(quoted_prefix)
        .take(8)
        .collect()
}

/// The note as Markdown: its details as front matter, then the title and the
/// body exactly as written.
fn to_markdown(note: &Note) -> String {
    let mut out = String::from("---\n");
    for (key, time) in [("created", note.created_at), ("updated", note.updated_at)] {
        if let Some(time) = DateTime::from_timestamp_millis(time) {
            let time = time.to_rfc3339_opts(SecondsFormat::Secs, true);
            out.push_str(&format!("{key}: {time}\n"));
        }
    }
    if !note.tags.is_empty() {
        // A JSON string is also a valid YAML string.
        let tags: Vec<String> = note
            .tags
            .iter()
            .map(|tag| serde_json::Value::from(tag.as_str()).to_string())
            .collect();
        out.push_str(&format!("tags: [{}]\n", tags.join(", ")));
    }
    out.push_str("---\n\n");
    if !note.title.is_empty() {
        out.push_str(&format!("# {}\n\n", note.title));
    }
    out.push_str(&note.body);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// A file name for the exported note that every platform accepts.
pub fn export_file_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut stem: String = clean_title(&cleaned)
        .chars()
        .take(MAX_FILE_STEM_CHARS)
        .collect();
    stem = stem.trim_matches(['.', ' ']).to_string();
    let device = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4
            && (device.starts_with("COM") || device.starts_with("LPT"))
            && device.ends_with(|c: char| c.is_ascii_digit()));
    if stem.is_empty() {
        stem = "Note".to_string();
    } else if reserved {
        stem.insert_str(0, "Note ");
    }
    format!("{stem}.md")
}

/// The full-text search tables of notes and meetings.
const SEARCH_TABLES: [&str; 3] = ["notes_fts", "meetings_fts", "meeting_blocks_fts"];

/// Makes the search tables drop the words of deleted text. FTS5 otherwise only
/// marks them as deleted, whatever `secure_delete` says, so they stay readable
/// in the file. The setting is stored in the file; the first time, a rebuild
/// also clears what earlier versions left. Not a migration, so an older app
/// version can still open the database.
fn forget_deleted_words(conn: &mut Connection) -> Result<()> {
    for table in SEARCH_TABLES {
        let set: bool = conn.query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM {table}_config WHERE k = 'secure-delete' AND v = 1)"
            ),
            [],
            |row| row.get(0),
        )?;
        if set {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute(
            &format!("INSERT INTO {table}({table}, rank) VALUES ('secure-delete', 1)"),
            [],
        )?;
        tx.execute(
            &format!("INSERT INTO {table}({table}) VALUES ('rebuild')"),
            [],
        )?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> NotesStore {
        NotesStore::new(PathBuf::from(":memory:"))
    }

    #[test]
    fn retention_trashes_old_notes_and_empties_an_old_trash() {
        let store = store();
        let day = 24 * 60 * 60 * 1000;
        let old = store.create("Old", "kept long ago", &[]).unwrap();
        let fresh = store.create("Fresh", "today", &[]).unwrap();
        let binned = store.create("Binned", "", &[]).unwrap();
        store.trash(binned.id).unwrap();
        let now = now_ms() + 40 * day;
        store
            .with(|conn| {
                conn.execute(
                    "UPDATE notes SET updated_at = ?2 WHERE id = ?1",
                    params![fresh.id, now],
                )?;
                Ok(())
            })
            .unwrap();
        // Keep forever changes nothing.
        assert_eq!(
            store.apply_retention(now, None, None, None).unwrap(),
            Removed::default()
        );
        let removed = store
            .apply_retention(now, None, Some(30), Some(30))
            .unwrap();
        assert_eq!(removed.notes_deleted, 1);
        assert_eq!(removed.notes_trashed, 1);
        assert!(store.get(binned.id).is_err());
        assert!(store.get(old.id).unwrap().deleted_at.is_some());
        assert!(store.get(fresh.id).unwrap().deleted_at.is_none());
        // The note just trashed stays in the trash until its own time is up.
        let again = store
            .apply_retention(now, None, Some(30), Some(30))
            .unwrap();
        assert_eq!(again, Removed::default());
    }

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|tag| tag.to_string()).collect()
    }

    fn search(store: &NotesStore, text: &str) -> Vec<String> {
        let filter = NoteFilter {
            search: Some(text.to_string()),
            ..Default::default()
        };
        let page = store.list(&filter, 0, 50).unwrap();
        page.notes.into_iter().map(|n| n.title).collect()
    }

    /// A fresh folder for a test that needs real files.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vw-notes-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn migrations_are_valid() {
        Migrations::new(MIGRATIONS.to_vec()).validate().unwrap();
    }

    #[test]
    fn quick_notes_go_to_one_note() {
        let store = store();
        let first = store.find_or_create("Quick notes").unwrap();
        assert_eq!(
            (first.title.as_str(), first.body.as_str()),
            ("Quick notes", "")
        );
        store.append_dictation(first.id, "milk", "Milk.").unwrap();
        assert_eq!(store.find_or_create("Quick notes").unwrap().id, first.id);
        // A note with another title, or one in the trash, is not reused.
        store.create("Quick notes old", "", &[]).unwrap();
        store.trash(first.id).unwrap();
        let second = store.find_or_create("Quick notes").unwrap();
        assert_ne!(second.id, first.id);
        assert_eq!(second.body, "");
    }

    #[test]
    fn a_list_changes_as_it_stands_now() {
        let store = store();
        let list = store.create("Shopping list", "Milk", &[]).unwrap();
        store.create("Plan", "", &[]).unwrap();
        let gone = store.create("Old list", "", &[]).unwrap();
        store.trash(gone.id).unwrap();
        let lists = store.titled(|title| title.ends_with(" list")).unwrap();
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].id, list.id);

        store.append_dictation(list.id, "eggs", "Eggs").unwrap();
        let changed = store
            .change_body(list.id, &|body| format!("{body}\nTea"))
            .unwrap();
        assert!(changed.body.starts_with("Milk") && changed.body.ends_with("Eggs\nTea"));
        assert_eq!(changed.revision, list.revision + 2);
        assert!(store.change_body(gone.id, &|_| String::new()).is_err());
    }

    #[test]
    fn export_all_writes_one_file_per_note() {
        let store = store();
        let dir = temp_dir("export-all");
        fs::write(dir.join("Keep me.txt"), "not a note").unwrap();
        store.create("Plan", "First", &tags(&["work"])).unwrap();
        store.create("plan", "Second", &[]).unwrap();
        store
            .create("", "\nCall the bank\nabout fees", &[])
            .unwrap();
        let gone = store.create("Old", "x", &[]).unwrap();
        store.trash(gone.id).unwrap();

        assert_eq!(store.export_all(&dir).unwrap(), 3);
        let mut names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["Call the bank.md", "Keep me.txt", "Plan.md", "plan (2).md"]
        );
        let plan = fs::read_to_string(dir.join("Plan.md")).unwrap();
        assert!(plan.contains("tags: [\"work\"]") && plan.ends_with("# Plan\n\nFirst\n"));

        // Exporting again replaces the copies instead of adding more.
        assert_eq!(store.export_all(&dir).unwrap(), 3);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pinned_notes_come_first_and_are_kept() {
        let store = store();
        let day = 24 * 60 * 60 * 1000;
        let old = store.create("Old", "keep on top", &[]).unwrap();
        store.create("New", "later", &[]).unwrap();
        store.pin(old.id, true).unwrap();
        store.pin(old.id, true).unwrap();
        let titles = || {
            let page = store.list(&NoteFilter::default(), 0, 10).unwrap();
            page.notes
                .into_iter()
                .map(|note| format!("{}{}", if note.pinned { "* " } else { "" }, note.title))
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(), ["* Old", "New"]);
        // Pinning is not an edit, so an open editor can still save.
        assert_eq!(store.get(old.id).unwrap().revision, old.revision);

        let removed = store
            .apply_retention(now_ms() + 40 * day, None, Some(30), None)
            .unwrap();
        assert_eq!(removed.notes_trashed, 1);
        assert_eq!(titles(), ["* Old"]);

        // The trash lets go of the pin.
        store.trash(old.id).unwrap();
        assert!(store.pin(old.id, true).is_err());
        store.restore(old.id).unwrap();
        assert_eq!(titles(), ["Old"]);
        store.pin(old.id, true).unwrap();
        store.pin(old.id, false).unwrap();
        assert_eq!(titles(), ["Old"]);
    }

    #[test]
    fn a_meeting_finds_its_own_notes() {
        let store = store();
        assert!(store.meeting_notes(7).unwrap().is_empty());
        let note = store
            .create_meeting_note(7, "Standup", "Ask about the date", &[])
            .unwrap();
        assert_eq!(note.meeting_id, Some(7));
        store.create("Other", "", &[]).unwrap();
        assert_eq!(store.meeting_notes(7).unwrap(), [note.clone()]);
        assert!(store.meeting_notes(8).unwrap().is_empty());
        store.trash(note.id).unwrap();
        assert!(store.meeting_notes(7).unwrap().is_empty());
    }

    #[test]
    fn notes_survive_reopening() {
        let dir = temp_dir("reopen");
        let path = dir.join("notes.db");
        let id = NotesStore::new(path.clone())
            .create("Plan", "First line", &tags(&["work"]))
            .unwrap()
            .id;
        let note = NotesStore::new(path).get(id).unwrap();
        assert_eq!(
            (note.title.as_str(), note.body.as_str()),
            ("Plan", "First line")
        );
        assert_eq!(note.tags, ["work"]);
        assert_eq!(note.revision, 1);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Which of `words` can be read in the database file, in any case.
    fn readable(path: &Path, words: &[&'static str]) -> Vec<&'static str> {
        let bytes = fs::read(path).unwrap().to_ascii_lowercase();
        let found = |word: &str| {
            bytes
                .windows(word.len())
                .any(|part| part == word.as_bytes())
        };
        words.iter().copied().filter(|word| found(word)).collect()
    }

    #[test]
    fn deleted_and_replaced_words_cannot_be_read_in_the_file() {
        let dir = temp_dir("forget");
        let path = dir.join("notes.db");
        let store = NotesStore::new(path.clone());
        let gone = store.create("Zyxquorvath", "grommelspith", &[]).unwrap();
        let kept = store.create("Kept", "brindlewexo", &[]).unwrap();
        let meeting = store.start_meeting("Plimbratoo", &[], "").unwrap();
        let words = ["zyxquorvath", "grommelspith", "brindlewexo", "plimbratoo"];
        assert_eq!(readable(&path, &words), words);

        store.trash(gone.id).unwrap();
        store.delete_forever(gone.id).unwrap();
        store
            .save(kept.id, kept.revision, "Kept", "fenquilar", &[])
            .unwrap();
        store.delete_meeting(meeting.id).unwrap();
        assert!(readable(&path, &words).is_empty());
        assert_eq!(readable(&path, &["fenquilar"]), ["fenquilar"]);
        assert_eq!(search(&store, "fenquilar").len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn words_an_earlier_version_left_in_the_search_index_are_cleared() {
        let dir = temp_dir("forget-old");
        let path = dir.join("notes.db");
        let mut conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "secure_delete", true).unwrap();
        Migrations::new(MIGRATIONS.to_vec())
            .to_latest(&mut conn)
            .unwrap();
        conn.execute_batch(
            "INSERT INTO notes (title, body, created_at, updated_at)
             VALUES ('Old', 'grommelspith', 1, 1), ('Kept', 'fenquilar', 1, 1);
             DELETE FROM notes WHERE title = 'Old';",
        )
        .unwrap();
        drop(conn);
        assert_eq!(readable(&path, &["grommelspith"]), ["grommelspith"]);

        let store = NotesStore::new(path.clone());
        assert_eq!(search(&store, "fenquilar").len(), 1);
        assert!(readable(&path, &["grommelspith"]).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_newer_database_is_refused_and_left_unchanged() {
        let dir = temp_dir("newer");
        let path = dir.join("notes.db");
        NotesStore::new(path.clone())
            .create("Keep", "", &[])
            .unwrap();
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();

        assert!(NotesStore::new(path).create("New", "", &[]).is_err());
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM notes", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        drop(conn);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_open_failure_is_retried() {
        let dir = temp_dir("retry");
        let missing = dir.join("later");
        let store = NotesStore::new(missing.join("notes.db"));
        assert!(store.create("A", "", &[]).is_err());
        fs::create_dir(&missing).unwrap();
        assert!(store.create("A", "", &[]).is_ok());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn autosave_bumps_the_revision_only_for_a_change() {
        let store = store();
        let note = store.create("", "", &[]).unwrap();
        let NoteSave::Saved { note: saved } = store
            .save(note.id, 1, "Title", "Body", &tags(&["a"]))
            .unwrap()
        else {
            panic!("conflict");
        };
        assert_eq!(saved.revision, 2);
        let again = store
            .save(note.id, 2, "Title", "Body", &tags(&["a"]))
            .unwrap();
        assert_eq!(again, NoteSave::Saved { note: saved });
    }

    #[test]
    fn a_stale_autosave_changes_nothing() {
        let store = store();
        let note = store.create("Title", "Typed", &[]).unwrap();
        store
            .append_dictation(note.id, "dictated", "Dictated.")
            .unwrap();
        let outcome = store
            .save(note.id, note.revision, "Title", "Typed more", &[])
            .unwrap();
        let NoteSave::Conflict { current } = outcome else {
            panic!("saved over the dictation");
        };
        assert_eq!(current.body, "Typed\nDictated.");
        assert_eq!(store.get(note.id).unwrap(), current);
    }

    #[test]
    fn dictation_is_appended_and_its_raw_text_kept() {
        let store = store();
        let id = store.create("", "", &[]).unwrap().id;
        store.append_dictation(id, "first raw", " First. ").unwrap();
        store.append_dictation(id, "second raw", "Second.").unwrap();
        assert_eq!(store.get(id).unwrap().body, "First.\nSecond.");

        // The raw text outlives an edit that removes the inserted text.
        let revision = store.get(id).unwrap().revision;
        store.save(id, revision, "", "", &[]).unwrap();
        let kept = store.dictations(id).unwrap();
        assert_eq!(
            kept.iter()
                .map(|d| (d.raw_text.as_str(), d.inserted_text.as_str()))
                .collect::<Vec<_>>(),
            [("second raw", "Second."), ("first raw", "First.")]
        );
    }

    #[test]
    fn an_empty_dictation_or_one_into_the_trash_is_refused() {
        let store = store();
        let id = store.create("", "Body", &[]).unwrap().id;
        assert!(store.append_dictation(id, "", "  ").is_err());
        store.trash(id).unwrap();
        assert!(store.append_dictation(id, "text", "Text.").is_err());
        assert!(store.append_dictation(999, "text", "Text.").is_err());
        assert_eq!(store.get(id).unwrap().body, "Body");
        assert!(store.dictations(id).unwrap().is_empty());
    }

    #[test]
    fn search_follows_every_change() {
        let store = store();
        let id = store
            .create("Roadmap", "Ship the recorder", &tags(&["planning"]))
            .unwrap()
            .id;
        store.create("Groceries", "Café, milk", &[]).unwrap();
        assert_eq!(search(&store, "recorder"), ["Roadmap"]);
        assert_eq!(search(&store, "rec ship"), ["Roadmap"]);
        assert_eq!(search(&store, "planning"), ["Roadmap"]);
        assert_eq!(search(&store, "cafe"), ["Groceries"]);

        store
            .save(id, 1, "Roadmap", "Ship the editor", &[])
            .unwrap();
        assert!(search(&store, "recorder").is_empty());
        assert!(search(&store, "planning").is_empty());
        store.append_dictation(id, "kestrel", "Kestrel.").unwrap();
        assert_eq!(search(&store, "kestrel"), ["Roadmap"]);

        store.trash(id).unwrap();
        assert!(search(&store, "kestrel").is_empty());
        store.restore(id).unwrap();
        assert_eq!(search(&store, "kestrel"), ["Roadmap"]);
        store.trash(id).unwrap();
        store.delete_forever(id).unwrap();
        assert!(search(&store, "kestrel").is_empty());
        let check = store.with(|conn| {
            conn.execute(
                "INSERT INTO notes_fts(notes_fts, rank) VALUES ('integrity-check', 1)",
                [],
            )?;
            Ok(())
        });
        check.unwrap();
    }

    #[test]
    fn a_search_no_note_has_in_full_finds_the_closest_ones() {
        let store = store();
        for (title, body) in [
            ("Kitchen", "The plumber comes on Friday."),
            ("Trip", "Book the hotel for Friday, then the train."),
            ("Reading", "A book about bread."),
        ] {
            store.create(title, body, &[]).unwrap();
        }
        // Every word: only that note.
        assert_eq!(search(&store, "hotel friday"), ["Trip"]);
        // No note has all three; the one with more of them comes first.
        assert_eq!(search(&store, "hotel train ticket")[0], "Trip");
        assert_eq!(
            search(&store, "what about the plumber invoice"),
            ["Kitchen"]
        );
        assert!(search(&store, "the unicorn").is_empty());
    }

    #[test]
    fn search_text_is_never_query_syntax() {
        let store = store();
        store
            .create("C++ notes", "Use NOT, \"quotes\" and a-b", &[])
            .unwrap();
        for text in [
            "c++",
            "NOT",
            "\"quotes",
            "a-b",
            "title:notes",
            "notes*",
            "(notes",
            "AND",
            "^use",
            "'",
            "++",
            "\"",
            "*",
            "\0",
        ] {
            search(&store, text);
        }
        assert_eq!(search(&store, "c++"), ["C++ notes"]);
        assert_eq!(search(&store, "\"quotes"), ["C++ notes"]);
        assert!(search(&store, "++").is_empty());
    }

    #[test]
    fn a_title_match_ranks_above_a_body_match() {
        let store = store();
        store.create("Other", "about latency", &[]).unwrap();
        store.create("Latency", "numbers", &[]).unwrap();
        store.create("Third", "more latency", &[]).unwrap();
        assert_eq!(search(&store, "latency")[0], "Latency");
    }

    #[test]
    fn listing_pages_filters_by_tag_and_previews() {
        let store = store();
        for n in 0..5 {
            let tag = if n % 2 == 0 { "even" } else { "odd" };
            store
                .create(
                    &format!("Note {n}"),
                    "line one\n\n  line two",
                    &tags(&[tag]),
                )
                .unwrap();
        }
        let page = store.list(&NoteFilter::default(), 0, 2).unwrap();
        assert!(page.has_more);
        assert_eq!(page.notes[0].preview, "line one line two");
        let titles = |page: NotePage| page.notes.into_iter().map(|n| n.title).collect::<Vec<_>>();
        assert_eq!(titles(page), ["Note 4", "Note 3"]);
        let last = store.list(&NoteFilter::default(), 4, 2).unwrap();
        assert!(!last.has_more);
        assert_eq!(titles(last), ["Note 0"]);
        let odd = NoteFilter {
            tag: Some("#odd".to_string()),
            ..Default::default()
        };
        assert_eq!(
            titles(store.list(&odd, 0, 9).unwrap()),
            ["Note 3", "Note 1"]
        );
        assert_eq!(store.tags().unwrap(), ["even", "odd"]);
    }

    #[test]
    fn a_long_body_preview_is_cut() {
        let store = store();
        store.create("", &"é".repeat(2000), &[]).unwrap();
        let page = store.list(&NoteFilter::default(), 0, 1).unwrap();
        assert_eq!(page.notes[0].preview.chars().count(), PREVIEW_CHARS + 1);
    }

    #[test]
    fn tags_are_cleaned() {
        let store = store();
        let note = store
            .create(
                "",
                "",
                &tags(&["#Work", " work ", "two\nwords", "", "#", "b"]),
            )
            .unwrap();
        assert_eq!(note.tags, ["Work", "two words", "b"]);
    }

    #[test]
    fn only_a_trashed_note_can_be_deleted_forever() {
        let store = store();
        let id = store.create("", "Body", &[]).unwrap().id;
        store.append_dictation(id, "raw", "Text.").unwrap();
        assert!(store.delete_forever(id).is_err());
        store.trash(id).unwrap();
        assert!(store.save(id, 3, "", "Edit", &[]).is_err());
        let trash = NoteFilter {
            trash: true,
            ..Default::default()
        };
        assert_eq!(store.list(&trash, 0, 9).unwrap().notes.len(), 1);
        store.delete_forever(id).unwrap();
        assert!(store.get(id).is_err());
        assert!(store.dictations(id).unwrap().is_empty());
        assert!(store.trash(id).is_err());
        // A new note never takes over the deleted one's id.
        assert!(store.create("", "", &[]).unwrap().id > id);
    }

    #[test]
    fn emptying_the_trash_needs_the_number_asked_about() {
        let store = store();
        let kept = store.create("", "Kept", &[]).unwrap().id;
        let first = store.create("", "First", &[]).unwrap().id;
        let second = store.create("", "Second", &[]).unwrap().id;
        store.append_dictation(first, "raw", "Text.").unwrap();
        store.pin(first, true).unwrap();
        assert!(store.trash(first).unwrap());
        assert!(!store.trash(second).unwrap());
        assert_eq!(store.count_trash().unwrap(), 2);
        assert!(!store.empty_trash(1).unwrap());
        assert_eq!(store.count_trash().unwrap(), 2);
        assert!(store.empty_trash(2).unwrap());
        assert_eq!(store.count_trash().unwrap(), 0);
        assert!(store.get(first).is_err());
        assert!(store.dictations(first).unwrap().is_empty());
        assert_eq!(store.get(kept).unwrap().body, "Kept");
    }

    #[test]
    fn markdown_keeps_the_body_verbatim() {
        let note = Note {
            id: 1,
            title: "Plan: Q1".to_string(),
            body: "- item\n\n```rust\nlet x = 1;\n```".to_string(),
            tags: tags(&["a", "has \"quote\""]),
            meeting_id: None,
            created_at: 1_700_000_000_000,
            updated_at: 1_700_000_060_000,
            revision: 1,
            deleted_at: None,
        };
        assert_eq!(
            to_markdown(&note),
            "---\ncreated: 2023-11-14T22:13:20Z\nupdated: 2023-11-14T22:14:20Z\n\
             tags: [\"a\", \"has \\\"quote\\\"\"]\n---\n\n# Plan: Q1\n\n\
             - item\n\n```rust\nlet x = 1;\n```\n"
        );
    }

    #[test]
    fn export_replaces_the_file_and_leaves_no_temporary_one() {
        let dir = temp_dir("export");
        let store = store();
        let id = store.create("Plan", "Body", &[]).unwrap().id;
        let path = dir.join("Plan.md");
        fs::write(&path, "old").unwrap();
        store.export_markdown(id, &path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.ends_with("# Plan\n\nBody\n"), "{text}");
        assert!(store
            .export_markdown(id, &dir.join("missing").join("x.md"))
            .is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_names_are_safe() {
        for (title, expected) in [
            ("Weekly plan", "Weekly plan.md"),
            ("a/b\\c: \"d\"?", "a b c d.md"),
            ("", "Note.md"),
            ("...", "Note.md"),
            ("../../x", "x.md"),
            ("CON", "Note CON.md"),
            ("com1.txt", "Note com1.txt.md"),
            ("Console", "Console.md"),
        ] {
            assert_eq!(export_file_name(title), expected, "{title}");
        }
        assert_eq!(
            export_file_name(&"x".repeat(300)).len(),
            MAX_FILE_STEM_CHARS + 3
        );
    }
}
