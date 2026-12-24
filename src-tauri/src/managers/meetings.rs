//! Saved meetings: their live transcript blocks, speaker names and searchable
//! history, kept in `notes.db` beside the notes.
//!
//! Blocks are written as they change, so a crash keeps everything already
//! said; a meeting left without an end time is closed on the next start. Names
//! are stored per speaker key, so naming "Others" or "Speaker 2" relabels all
//! of that speaker's blocks, earlier and later, in that meeting only.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{anyhow, Context, Result};
use chrono::{Local, TimeZone};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::meeting_folders::{folder_names_on_disk, folder_of};
use super::notes::{
    every_tag, export_file_name, fts_query, join_tags, now_ms, split_tags, telling_words,
    unique_file_name, write_atomically, NotesStore,
};
use crate::meeting::blocks::{Block, Source};
use crate::meeting::export;

/// The second `notes.db` migration.
pub const MEETINGS_MIGRATION: &str = "CREATE TABLE meetings (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        started_at INTEGER NOT NULL,
        ended_at INTEGER,
        sources TEXT NOT NULL DEFAULT '',
        model TEXT NOT NULL DEFAULT '',
        gaps TEXT NOT NULL DEFAULT '[]'
    );
    CREATE TABLE meeting_blocks (
        meeting_id INTEGER NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
        block_id INTEGER NOT NULL,
        source TEXT NOT NULL,
        speaker_key TEXT NOT NULL,
        text TEXT NOT NULL,
        start_ms INTEGER NOT NULL,
        end_ms INTEGER NOT NULL,
        is_final INTEGER NOT NULL,
        PRIMARY KEY (meeting_id, block_id)
    );
    CREATE TABLE meeting_speakers (
        meeting_id INTEGER NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
        speaker_key TEXT NOT NULL,
        name TEXT NOT NULL,
        PRIMARY KEY (meeting_id, speaker_key)
    );
    CREATE VIRTUAL TABLE meetings_fts USING fts5(
        title, content='meetings', content_rowid='id',
        tokenize='unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER meetings_fts_insert AFTER INSERT ON meetings BEGIN
        INSERT INTO meetings_fts(rowid, title) VALUES (new.id, new.title);
    END;
    CREATE TRIGGER meetings_fts_delete AFTER DELETE ON meetings BEGIN
        INSERT INTO meetings_fts(meetings_fts, rowid, title) VALUES ('delete', old.id, old.title);
    END;
    CREATE TRIGGER meetings_fts_update AFTER UPDATE OF title ON meetings BEGIN
        INSERT INTO meetings_fts(meetings_fts, rowid, title) VALUES ('delete', old.id, old.title);
        INSERT INTO meetings_fts(rowid, title) VALUES (new.id, new.title);
    END;
    CREATE VIRTUAL TABLE meeting_blocks_fts USING fts5(
        text, content='meeting_blocks', content_rowid='rowid',
        tokenize='unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER meeting_blocks_fts_insert AFTER INSERT ON meeting_blocks BEGIN
        INSERT INTO meeting_blocks_fts(rowid, text) VALUES (new.rowid, new.text);
    END;
    CREATE TRIGGER meeting_blocks_fts_delete AFTER DELETE ON meeting_blocks BEGIN
        INSERT INTO meeting_blocks_fts(meeting_blocks_fts, rowid, text)
        VALUES ('delete', old.rowid, old.text);
    END;
    CREATE TRIGGER meeting_blocks_fts_update AFTER UPDATE OF text ON meeting_blocks BEGIN
        INSERT INTO meeting_blocks_fts(meeting_blocks_fts, rowid, text)
        VALUES ('delete', old.rowid, old.text);
        INSERT INTO meeting_blocks_fts(rowid, text) VALUES (new.rowid, new.text);
    END;";

/// A meeting's tags, one per line. Not a migration, so an older app version
/// can still open the database.
pub const TAGS_TABLE: &str = "CREATE TABLE IF NOT EXISTS meeting_tags (
    meeting_id INTEGER PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
    tags TEXT NOT NULL
);";

/// The blocks marked as important. Not a migration, as above.
pub const MARKS_TABLE: &str = "CREATE TABLE IF NOT EXISTS meeting_marks (
    meeting_id INTEGER NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    block_id INTEGER NOT NULL,
    PRIMARY KEY (meeting_id, block_id)
);";

const MAX_LIST: u32 = 200;
const NAME_CHARS: usize = 60;
const TITLE_CHARS: usize = 200;
/// How many names from earlier meetings are offered.
const KNOWN_NAMES: u32 = 50;
/// The most speakers a meeting can hold.
const MAX_SPEAKERS: u32 = 99;

/// A stretch of a source's audio that is missing from the transcript, shown
/// rather than hidden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct Gap {
    pub source: Source,
    pub start_ms: u64,
    pub end_ms: u64,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct Meeting {
    pub id: i64,
    pub title: String,
    /// Milliseconds since the Unix epoch; block times count from here.
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub sources: Vec<Source>,
    pub model: String,
    pub gaps: Vec<Gap>,
}

/// A meeting with its transcript, as the view and Copy read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct MeetingTranscript {
    pub meeting: Meeting,
    pub blocks: Vec<Block>,
    /// Only the speakers the user named; others use their default names.
    pub names: HashMap<String, String>,
    pub tags: Vec<String>,
    /// The folder it is in.
    pub folder: Option<i64>,
    /// The blocks marked as important.
    pub marks: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct MeetingSummary {
    pub id: i64,
    pub title: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub block_count: i64,
    pub tags: Vec<String>,
    /// The folder it is in.
    pub folder: Option<i64>,
}

/// How much meetings were used over some time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct MeetingUse {
    pub meetings: u32,
    pub ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct MeetingPage {
    pub meetings: Vec<MeetingSummary>,
    pub has_more: bool,
}

impl NotesStore {
    /// Starts a meeting record. An empty title becomes the local start time.
    pub fn start_meeting(&self, title: &str, sources: &[Source], model: &str) -> Result<Meeting> {
        self.with(|conn| {
            let now = now_ms();
            let title = clean(title, TITLE_CHARS);
            let title = if title.is_empty() {
                default_title(now)
            } else {
                title
            };
            conn.execute(
                "INSERT INTO meetings (title, started_at, sources, model) VALUES (?1, ?2, ?3, ?4)",
                params![title, now, join_sources(sources), model],
            )?;
            get_meeting(conn, conn.last_insert_rowid())
        })
    }

    /// Writes a block as it is now; a later version replaces it.
    pub fn save_block(&self, meeting_id: i64, block: &Block) -> Result<()> {
        self.with(|conn| {
            conn.execute(
                "INSERT INTO meeting_blocks
                    (meeting_id, block_id, source, speaker_key, text, start_ms, end_ms, is_final)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (meeting_id, block_id) DO UPDATE SET
                    speaker_key = excluded.speaker_key, text = excluded.text,
                    start_ms = excluded.start_ms, end_ms = excluded.end_ms,
                    is_final = excluded.is_final",
                params![
                    meeting_id,
                    block.id as i64,
                    source_name(block.source),
                    block.speaker_key,
                    block.text,
                    block.start_ms as i64,
                    block.end_ms as i64,
                    block.is_final,
                ],
            )?;
            Ok(())
        })
    }

    pub fn remove_block(&self, meeting_id: i64, block_id: u64) -> Result<()> {
        self.with(|conn| {
            conn.execute(
                "DELETE FROM meeting_blocks WHERE meeting_id = ?1 AND block_id = ?2",
                params![meeting_id, block_id as i64],
            )?;
            set_mark(conn, meeting_id, block_id as i64, false)
        })
    }

    /// Marks a block as important, or takes the mark off.
    pub fn mark_block(&self, meeting_id: i64, block_id: u64, marked: bool) -> Result<()> {
        self.with(|conn| {
            get_block(conn, meeting_id, block_id)?;
            set_mark(conn, meeting_id, block_id as i64, marked)
        })
    }

    /// Marks what was said last; `None` when nothing was said yet.
    pub fn mark_latest_block(&self, meeting_id: i64) -> Result<Option<u64>> {
        self.with(|conn| {
            let latest: Option<i64> = conn
                .query_row(
                    "SELECT block_id FROM meeting_blocks WHERE meeting_id = ?1 AND text <> ''
                     ORDER BY end_ms DESC, block_id DESC LIMIT 1",
                    [meeting_id],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(id) = latest {
                set_mark(conn, meeting_id, id, true)?;
            }
            Ok(latest.map(|id| id as u64))
        })
    }

    /// Closes a meeting: now, or `length_ms` after its start for a recording
    /// opened as one.
    pub fn end_meeting(&self, id: i64, gaps: &[Gap], length_ms: Option<u64>) -> Result<Meeting> {
        self.with(|conn| {
            let changed = conn.execute(
                "UPDATE meetings SET ended_at = COALESCE(started_at + ?4, ?2), gaps = ?3
                 WHERE id = ?1",
                params![
                    id,
                    now_ms(),
                    serde_json::to_string(gaps)?,
                    length_ms.map(|ms| ms as i64)
                ],
            )?;
            if changed == 0 {
                return Err(not_found(id));
            }
            get_meeting(conn, id)
        })
    }

    /// Closes meetings a crash left open: they end at their last block, and
    /// their blocks count as final. Returns how many were closed.
    pub fn close_unfinished_meetings(&self) -> Result<usize> {
        self.with(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE meeting_blocks SET is_final = 1 WHERE meeting_id IN
                    (SELECT id FROM meetings WHERE ended_at IS NULL)",
                [],
            )?;
            let closed = tx.execute(
                "UPDATE meetings SET ended_at = started_at + COALESCE(
                    (SELECT MAX(end_ms) FROM meeting_blocks WHERE meeting_id = meetings.id), 0)
                 WHERE ended_at IS NULL",
                [],
            )?;
            tx.commit()?;
            Ok(closed)
        })
    }

    pub fn rename_meeting(&self, id: i64, title: &str) -> Result<Meeting> {
        self.with(|conn| {
            let current = get_meeting(conn, id)?;
            let title = clean(title, TITLE_CHARS);
            let title = if title.is_empty() {
                default_title(current.started_at)
            } else {
                title
            };
            conn.execute(
                "UPDATE meetings SET title = ?2 WHERE id = ?1",
                params![id, title],
            )?;
            get_meeting(conn, id)
        })
    }

    /// Names a speaker for the whole meeting; an empty name goes back to the
    /// default ("You", "Others", "Speaker N").
    pub fn name_speaker(&self, meeting_id: i64, speaker_key: &str, name: &str) -> Result<()> {
        self.with(|conn| {
            get_meeting(conn, meeting_id)?;
            let name = clean(name, NAME_CHARS);
            if name.is_empty() {
                conn.execute(
                    "DELETE FROM meeting_speakers WHERE meeting_id = ?1 AND speaker_key = ?2",
                    params![meeting_id, speaker_key],
                )?;
            } else {
                conn.execute(
                    "INSERT INTO meeting_speakers (meeting_id, speaker_key, name)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT (meeting_id, speaker_key) DO UPDATE SET name = excluded.name",
                    params![meeting_id, speaker_key, name],
                )?;
            }
            Ok(())
        })
    }

    /// Replaces a block's words with the user's correction; returns them as
    /// saved. Search finds the new words.
    pub fn correct_block(&self, meeting_id: i64, block_id: u64, text: &str) -> Result<String> {
        let text = text.trim();
        if text.is_empty() {
            return Err(anyhow!("The correction is empty"));
        }
        self.with(|conn| {
            let changed = conn.execute(
                "UPDATE meeting_blocks SET text = ?3 WHERE meeting_id = ?1 AND block_id = ?2",
                params![meeting_id, block_id as i64, text],
            )?;
            if changed == 0 {
                return Err(anyhow!("That part of the meeting was not found"));
            }
            Ok(text.to_string())
        })
    }

    /// Gives a block to another speaker, who may be new in this meeting.
    pub fn move_block(&self, meeting_id: i64, block_id: u64, speaker_key: &str) -> Result<()> {
        if !is_speaker_key(speaker_key) {
            return Err(anyhow!("That speaker is not known"));
        }
        self.with(|conn| {
            let changed = conn.execute(
                "UPDATE meeting_blocks SET speaker_key = ?3
                 WHERE meeting_id = ?1 AND block_id = ?2",
                params![meeting_id, block_id as i64, speaker_key],
            )?;
            if changed == 0 {
                return Err(anyhow!("That part of the meeting was not found"));
            }
            Ok(())
        })
    }

    /// Cuts a block in two where the user put the cursor; `first` and `second`
    /// are its words on either side. Its time is shared out by their length,
    /// and both keep the speaker. Returns the second block.
    pub fn split_block(
        &self,
        meeting_id: i64,
        block_id: u64,
        first: &str,
        second: &str,
    ) -> Result<Block> {
        let (first, second) = (first.trim(), second.trim());
        if first.is_empty() || second.is_empty() {
            return Err(anyhow!("There are no words on one side of the cursor"));
        }
        self.with(|conn| {
            let tx = conn.transaction()?;
            let block = get_block(&tx, meeting_id, block_id)?;
            let (before, after) = (first.chars().count(), second.chars().count());
            let length = block.end_ms.saturating_sub(block.start_ms);
            let cut = block.start_ms + length * before as u64 / (before + after) as u64;
            let id: i64 = tx.query_row(
                "SELECT MAX(block_id) + 1 FROM meeting_blocks WHERE meeting_id = ?1",
                [meeting_id],
                |row| row.get(0),
            )?;
            tx.execute(
                "UPDATE meeting_blocks SET text = ?3, end_ms = ?4
                 WHERE meeting_id = ?1 AND block_id = ?2",
                params![meeting_id, block_id as i64, first, cut as i64],
            )?;
            tx.execute(
                "INSERT INTO meeting_blocks
                    (meeting_id, block_id, source, speaker_key, text, start_ms, end_ms, is_final)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    meeting_id,
                    id,
                    source_name(block.source),
                    block.speaker_key,
                    second,
                    cut as i64,
                    block.end_ms as i64,
                    block.is_final,
                ],
            )?;
            tx.commit()?;
            Ok(Block {
                id: id as u64,
                text: second.to_string(),
                start_ms: cut,
                ..block
            })
        })
    }

    /// Adds a block's words to the one shown above it, whose speaker keeps
    /// them all. Returns the joined block.
    pub fn join_block(&self, meeting_id: i64, block_id: u64) -> Result<Block> {
        self.with(|conn| {
            let tx = conn.transaction()?;
            let block = get_block(&tx, meeting_id, block_id)?;
            let above: Option<i64> = tx
                .query_row(
                    "SELECT block_id FROM meeting_blocks
                     WHERE meeting_id = ?1 AND (start_ms, block_id) < (?2, ?3)
                     ORDER BY start_ms DESC, block_id DESC LIMIT 1",
                    params![meeting_id, block.start_ms as i64, block_id as i64],
                    |row| row.get(0),
                )
                .optional()?;
            let above = above.ok_or_else(|| anyhow!("Nothing was said before this"))?;
            let mut joined = get_block(&tx, meeting_id, above as u64)?;
            joined.text = format!("{} {}", joined.text.trim(), block.text.trim())
                .trim()
                .to_string();
            joined.end_ms = joined.end_ms.max(block.end_ms);
            tx.execute(
                "UPDATE meeting_blocks SET text = ?3, end_ms = ?4
                 WHERE meeting_id = ?1 AND block_id = ?2",
                params![meeting_id, above, joined.text, joined.end_ms as i64],
            )?;
            tx.execute(
                "DELETE FROM meeting_blocks WHERE meeting_id = ?1 AND block_id = ?2",
                params![meeting_id, block_id as i64],
            )?;
            // A mark on either half stays.
            tx.execute(
                "UPDATE OR REPLACE meeting_marks SET block_id = ?3
                 WHERE meeting_id = ?1 AND block_id = ?2",
                params![meeting_id, block_id as i64, above],
            )?;
            tx.commit()?;
            Ok(joined)
        })
    }

    /// Replaces a meeting's tags; returns them as saved.
    pub fn tag_meeting(&self, id: i64, tags: &[String]) -> Result<Vec<String>> {
        self.with(|conn| {
            get_meeting(conn, id)?;
            let tags = join_tags(tags);
            if tags.is_empty() {
                conn.execute("DELETE FROM meeting_tags WHERE meeting_id = ?1", [id])?;
            } else {
                conn.execute(
                    "INSERT INTO meeting_tags (meeting_id, tags) VALUES (?1, ?2)
                     ON CONFLICT (meeting_id) DO UPDATE SET tags = excluded.tags",
                    params![id, tags],
                )?;
            }
            Ok(split_tags(&tags))
        })
    }

    /// Every tag on any meeting, in alphabetical order.
    pub fn meeting_tags(&self) -> Result<Vec<String>> {
        self.with(|conn| {
            every_tag(
                conn,
                "SELECT tags FROM meeting_tags
                 WHERE meeting_id NOT IN (SELECT meeting_id FROM meeting_trash)",
            )
        })
    }

    /// Names given to speakers in any meeting, the latest meeting's first.
    pub fn speaker_names(&self) -> Result<Vec<String>> {
        self.with(|conn| {
            let names = conn
                .prepare(
                    "SELECT name FROM meeting_speakers
                     WHERE meeting_id NOT IN (SELECT meeting_id FROM meeting_trash)
                     GROUP BY name
                     ORDER BY MAX(meeting_id) DESC, name LIMIT ?1",
                )?
                .query_map([KNOWN_NAMES], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(names)
        })
    }

    /// A meeting as Markdown, with the user's own notes above the transcript.
    pub fn meeting_markdown(&self, transcript: &MeetingTranscript) -> Result<String> {
        let meeting = &transcript.meeting;
        let own_notes = self
            .meeting_notes(meeting.id)?
            .iter()
            .map(|note| note.body.trim())
            .filter(|body| !body.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        Ok(export::markdown(
            &meeting.title,
            &local_time(meeting.started_at, "%B %-d, %Y, %-I:%M %p"),
            &transcript.tags,
            &own_notes,
            &transcript.blocks,
            &transcript.names,
            &transcript.marks,
        ))
    }

    /// Writes every finished meeting, or only those in the folder `only` or with
    /// an id in `picked`, into `target` as Markdown, one file each, named after its day and title. A
    /// meeting in a folder goes into a folder of that name. A file with the
    /// same name is replaced; nothing else there is touched. Returns how many
    /// were written.
    pub fn export_all_meetings(
        &self,
        target: &Path,
        only: Option<i64>,
        picked: Option<&[i64]>,
    ) -> Result<usize> {
        let (ids, names) = self.with(|conn| {
            let mut ids = conn
                .prepare(
                    "SELECT m.id FROM meetings m
                     LEFT JOIN meeting_folders mf ON mf.meeting_id = m.id
                     WHERE m.ended_at IS NOT NULL AND (?1 IS NULL OR COALESCE(mf.folder_id, 0) = ?1)
                         AND m.id NOT IN (SELECT meeting_id FROM meeting_trash)
                     ORDER BY m.started_at, m.id",
                )?
                .query_map([only], |row| row.get::<_, i64>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if let Some(picked) = picked {
                ids.retain(|id| picked.contains(id));
            }
            Ok((ids, folder_names_on_disk(conn)?))
        })?;
        std::fs::create_dir_all(target).context("Could not create the export folder")?;
        let mut used: HashMap<Option<i64>, HashSet<String>> = HashMap::new();
        for id in &ids {
            let transcript = self.meeting_transcript(*id)?;
            let meeting = &transcript.meeting;
            let folder = match transcript.folder.and_then(|id| names.get(&id)) {
                Some(name) => target.join(name),
                None => target.to_path_buf(),
            };
            std::fs::create_dir_all(&folder).context("Could not create the export folder")?;
            let used = used.entry(transcript.folder).or_default();
            write_atomically(
                &folder.join(unique_file_name(&meeting_file_name(meeting), used)),
                &self.meeting_markdown(&transcript)?,
            )?;
        }
        Ok(ids.len())
    }

    /// Several meetings as one Markdown text, in the order given.
    pub fn meetings_markdown(&self, ids: &[i64]) -> Result<String> {
        let texts = ids
            .iter()
            .map(|id| self.meeting_markdown(&self.meeting_transcript(*id)?))
            .collect::<Result<Vec<_>>>()?;
        Ok(texts
            .iter()
            .map(|text| text.trim())
            .collect::<Vec<_>>()
            .join("\n\n"))
    }

    /// How many finished meetings started at `since` or later, and for how long
    /// they ran together.
    pub fn meeting_use(&self, since: i64) -> Result<MeetingUse> {
        self.with(|conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*), COALESCE(SUM(MAX(0, ended_at - started_at)), 0) FROM meetings
                 WHERE ended_at IS NOT NULL AND started_at >= ?1
                     AND id NOT IN (SELECT meeting_id FROM meeting_trash)",
                [since],
                |row| {
                    Ok(MeetingUse {
                        meetings: row.get(0)?,
                        ms: row.get(1)?,
                    })
                },
            )?)
        })
    }

    pub fn meeting_transcript(&self, id: i64) -> Result<MeetingTranscript> {
        self.with(|conn| {
            let meeting = get_meeting(conn, id)?;
            let mut statement = conn.prepare(
                "SELECT block_id, source, speaker_key, text, start_ms, end_ms, is_final
                 FROM meeting_blocks WHERE meeting_id = ?1 ORDER BY start_ms, block_id",
            )?;
            let blocks = statement
                .query_map([id], block_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut statement = conn
                .prepare("SELECT speaker_key, name FROM meeting_speakers WHERE meeting_id = ?1")?;
            let names = statement
                .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<HashMap<String, String>>>()?;
            let tags: Option<String> = conn
                .query_row(
                    "SELECT tags FROM meeting_tags WHERE meeting_id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?;
            let marks = conn
                .prepare(
                    "SELECT block_id FROM meeting_marks WHERE meeting_id = ?1 ORDER BY block_id",
                )?
                .query_map([id], |row| row.get::<_, i64>(0).map(|id| id as u64))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(MeetingTranscript {
                meeting,
                blocks,
                names,
                tags: split_tags(&tags.unwrap_or_default()),
                folder: folder_of(conn, id)?,
                marks,
            })
        })
    }

    /// Meetings newest first, only those with `tag`, in `folder` (`NO_FOLDER` for
    /// those in none) and started before `before`, if they are given; a search
    /// matches the title, any block's words or a tag. When none of them has
    /// every word, the meetings with the most of them come first.
    pub fn list_meetings(
        &self,
        search: Option<&str>,
        tag: Option<&str>,
        folder: Option<i64>,
        before: Option<i64>,
        offset: u32,
        limit: u32,
    ) -> Result<MeetingPage> {
        let limit = limit.clamp(1, MAX_LIST);
        self.with(|conn| {
            let query = search.and_then(fts_query);
            let tag = tag.unwrap_or("");
            // A search for the start of a tag finds it.
            let tag_start = query
                .as_ref()
                .map(|_| search.unwrap_or("").trim().trim_start_matches('#'))
                .unwrap_or("");
            let fetch = i64::from(limit) + 1;
            if let Some(query) = &query {
                let every: bool = conn.query_row(
                    "WITH gone AS (SELECT meeting_id FROM meeting_trash)
                     SELECT EXISTS(SELECT 1 FROM meetings_fts WHERE meetings_fts MATCH ?1
                                   AND rowid NOT IN gone)
                         OR EXISTS(SELECT 1 FROM meeting_blocks b
                                   WHERE b.meeting_id NOT IN gone AND b.rowid IN
                                       (SELECT rowid FROM meeting_blocks_fts
                                        WHERE meeting_blocks_fts MATCH ?1))
                         OR EXISTS(SELECT 1 FROM meeting_tags WHERE ?2 <> ''
                                   AND meeting_id NOT IN gone
                                   AND instr(char(10) || lower(tags), char(10) || lower(?2)) > 0)",
                    [query.as_str(), tag_start],
                    |row| row.get(0),
                )?;
                let words = telling_words(search.unwrap_or(""));
                if !every && !words.is_empty() {
                    return closest_meetings(conn, &words, tag, folder, before, offset, limit);
                }
            }
            let mut statement = conn.prepare(
                "SELECT m.id, m.title, m.started_at, m.ended_at,
                    (SELECT COUNT(*) FROM meeting_blocks b WHERE b.meeting_id = m.id) AS blocks,
                    t.tags, mf.folder_id
                 FROM meetings m LEFT JOIN meeting_tags t ON t.meeting_id = m.id
                 LEFT JOIN meeting_folders mf ON mf.meeting_id = m.id
                 WHERE m.id NOT IN (SELECT meeting_id FROM meeting_trash)
                 AND (?7 IS NULL OR m.started_at < ?7)
                 AND (?6 IS NULL OR COALESCE(mf.folder_id, 0) = ?6)
                 AND (?4 = ''
                    OR instr(char(10) || t.tags || char(10), char(10) || ?4 || char(10)) > 0)
                 AND (?1 IS NULL
                    OR m.id IN (SELECT rowid FROM meetings_fts WHERE meetings_fts MATCH ?1)
                    OR m.id IN (SELECT b.meeting_id FROM meeting_blocks b WHERE b.rowid IN
                        (SELECT rowid FROM meeting_blocks_fts WHERE meeting_blocks_fts MATCH ?1))
                    OR (?5 <> ''
                        AND instr(char(10) || lower(t.tags), char(10) || lower(?5)) > 0))
                 ORDER BY m.started_at DESC, m.id DESC
                 LIMIT ?2 OFFSET ?3",
            )?;
            let mut meetings = statement
                .query_map(
                    params![
                        query,
                        fetch,
                        i64::from(offset),
                        tag,
                        tag_start,
                        folder,
                        before
                    ],
                    meeting_summary,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let has_more = meetings.len() > limit as usize;
            meetings.truncate(limit as usize);
            Ok(MeetingPage { meetings, has_more })
        })
    }
}

fn meeting_summary(row: &rusqlite::Row) -> rusqlite::Result<MeetingSummary> {
    Ok(MeetingSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        started_at: row.get(2)?,
        ended_at: row.get(3)?,
        block_count: row.get(4)?,
        tags: split_tags(&row.get::<_, Option<String>>(5)?.unwrap_or_default()),
        folder: row.get(6)?,
    })
}

/// The meetings that have any of `words` (one FTS5 query each) in the title or
/// anywhere in the transcript, those with the most of them first; only those
/// with `tag` unless it is empty, and in `folder` and started before `before`
/// if they are given.
fn closest_meetings(
    conn: &Connection,
    words: &[String],
    tag: &str,
    folder: Option<i64>,
    before: Option<i64>,
    offset: u32,
    limit: u32,
) -> Result<MeetingPage> {
    let found: Vec<String> = (0..words.len())
        .map(|word| {
            let query = word + 1;
            format!(
                "SELECT {word} AS word, rowid AS id FROM meetings_fts
                 WHERE meetings_fts MATCH ?{query}
                 UNION SELECT {word}, b.meeting_id FROM meeting_blocks b WHERE b.rowid IN
                    (SELECT rowid FROM meeting_blocks_fts WHERE meeting_blocks_fts MATCH ?{query})"
            )
        })
        .collect();
    let in_folder = folder
        .map(|id| format!("AND COALESCE(mf.folder_id, 0) = {id}"))
        .unwrap_or_default();
    let in_time = before
        .map(|time| format!("AND m.started_at < {time}"))
        .unwrap_or_default();
    let mut statement = conn.prepare(&format!(
        "SELECT m.id, m.title, m.started_at, m.ended_at,
            (SELECT COUNT(*) FROM meeting_blocks b WHERE b.meeting_id = m.id) AS blocks,
            t.tags, mf.folder_id
         FROM meetings m
         JOIN (SELECT id, COUNT(DISTINCT word) AS words FROM ({}) GROUP BY id) f ON f.id = m.id
         LEFT JOIN meeting_tags t ON t.meeting_id = m.id
         LEFT JOIN meeting_folders mf ON mf.meeting_id = m.id
         WHERE (?{tag_at} = ''
            OR instr(char(10) || t.tags || char(10), char(10) || ?{tag_at} || char(10)) > 0)
         {in_folder} {in_time}
         AND m.id NOT IN (SELECT meeting_id FROM meeting_trash)
         ORDER BY f.words DESC, m.started_at DESC, m.id DESC
         LIMIT {} OFFSET {offset}",
        found.join(" UNION "),
        i64::from(limit) + 1,
        tag_at = words.len() + 1,
    ))?;
    let values = words.iter().map(String::as_str).chain([tag]);
    let mut meetings = statement
        .query_map(rusqlite::params_from_iter(values), meeting_summary)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let has_more = meetings.len() > limit as usize;
    meetings.truncate(limit as usize);
    Ok(MeetingPage { meetings, has_more })
}

fn set_mark(conn: &Connection, meeting_id: i64, block_id: i64, marked: bool) -> Result<()> {
    let sql = if marked {
        "INSERT OR IGNORE INTO meeting_marks (meeting_id, block_id) VALUES (?1, ?2)"
    } else {
        "DELETE FROM meeting_marks WHERE meeting_id = ?1 AND block_id = ?2"
    };
    conn.execute(sql, params![meeting_id, block_id])?;
    Ok(())
}

pub(super) fn get_meeting(conn: &Connection, id: i64) -> Result<Meeting> {
    conn.query_row(
        "SELECT id, title, started_at, ended_at, sources, model, gaps FROM meetings WHERE id = ?1",
        [id],
        |row| {
            let sources: String = row.get(4)?;
            let gaps: String = row.get(6)?;
            Ok(Meeting {
                id: row.get(0)?,
                title: row.get(1)?,
                started_at: row.get(2)?,
                ended_at: row.get(3)?,
                sources: sources.lines().map(parse_source).collect(),
                model: row.get(5)?,
                gaps: serde_json::from_str(&gaps).unwrap_or_default(),
            })
        },
    )
    .optional()?
    .ok_or_else(|| not_found(id))
}

/// One row of `block_id, source, speaker_key, text, start_ms, end_ms, is_final`.
fn block_from_row(row: &rusqlite::Row) -> rusqlite::Result<Block> {
    Ok(Block {
        id: row.get::<_, i64>(0)? as u64,
        source: parse_source(&row.get::<_, String>(1)?),
        speaker_key: row.get(2)?,
        text: row.get(3)?,
        start_ms: row.get::<_, i64>(4)? as u64,
        end_ms: row.get::<_, i64>(5)? as u64,
        is_final: row.get(6)?,
    })
}

fn get_block(conn: &Connection, meeting_id: i64, block_id: u64) -> Result<Block> {
    conn.query_row(
        "SELECT block_id, source, speaker_key, text, start_ms, end_ms, is_final
         FROM meeting_blocks WHERE meeting_id = ?1 AND block_id = ?2",
        params![meeting_id, block_id as i64],
        block_from_row,
    )
    .optional()?
    .ok_or_else(|| anyhow!("That part of the meeting was not found"))
}

fn not_found(id: i64) -> anyhow::Error {
    anyhow!("Meeting {id} not found")
}

fn source_name(source: Source) -> &'static str {
    match source {
        Source::Mic => "mic",
        Source::System => "system",
    }
}

fn parse_source(name: &str) -> Source {
    if name == "mic" {
        Source::Mic
    } else {
        Source::System
    }
}

fn join_sources(sources: &[Source]) -> String {
    sources
        .iter()
        .map(|&s| source_name(s))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One line, trimmed, at most `max` characters.
pub(super) fn clean(text: &str, max: usize) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

/// "you", "others" or "speaker-3".
fn is_speaker_key(key: &str) -> bool {
    let numbered = |key: &str| {
        let n = key.strip_prefix("speaker-")?.parse::<u32>().ok()?;
        // Not "speaker-03" or "speaker-+3".
        ((1..=MAX_SPEAKERS).contains(&n) && key == format!("speaker-{n}")).then_some(())
    };
    matches!(key, "you" | "others") || numbered(key).is_some()
}

fn local_time(ms: i64, format: &str) -> String {
    match Local.timestamp_millis_opt(ms).single() {
        Some(time) => time.format(format).to_string(),
        None => String::new(),
    }
}

/// The file name of an exported meeting: its day, then its title, so a folder
/// of them sorts by date.
pub fn meeting_file_name(meeting: &Meeting) -> String {
    let day = local_time(meeting.started_at, "%Y-%m-%d");
    export_file_name(&format!("{day} {}", meeting.title))
}

/// "Meeting, Dec 16, 2026 14:05" in local time.
pub(super) fn default_title(started_at: i64) -> String {
    match Local.timestamp_millis_opt(started_at).single() {
        Some(time) => format!("Meeting, {}", time.format("%b %-d, %Y %H:%M")),
        None => "Meeting".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn store() -> NotesStore {
        NotesStore::new(PathBuf::from(":memory:"))
    }

    fn block(id: u64, source: Source, speaker: &str, text: &str, start: u64) -> Block {
        Block {
            id,
            source,
            speaker_key: speaker.into(),
            text: text.into(),
            start_ms: start,
            end_ms: start + 1000,
            is_final: false,
        }
    }

    #[test]
    fn a_meeting_keeps_its_blocks_in_order_and_updates_them_in_place() {
        let store = store();
        let meeting = store
            .start_meeting("", &[Source::Mic, Source::System], "parakeet")
            .unwrap();
        assert!(meeting.title.starts_with("Meeting, "));
        assert_eq!(meeting.sources, vec![Source::Mic, Source::System]);
        store
            .save_block(meeting.id, &block(2, Source::System, "others", "Hi.", 3000))
            .unwrap();
        store
            .save_block(meeting.id, &block(1, Source::Mic, "you", "Hello", 0))
            .unwrap();
        let mut updated = block(1, Source::Mic, "you", "Hello everyone.", 0);
        updated.is_final = true;
        store.save_block(meeting.id, &updated).unwrap();
        let transcript = store.meeting_transcript(meeting.id).unwrap();
        let texts: Vec<_> = transcript.blocks.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, vec!["Hello everyone.", "Hi."]);
        assert!(transcript.blocks[0].is_final);
    }

    #[test]
    fn a_block_is_split_at_the_cursor_and_joined_again() {
        let store = store();
        let id = store
            .start_meeting("Plan", &[Source::System], "")
            .unwrap()
            .id;
        store
            .save_block(
                id,
                &block(1, Source::System, "others", "Shall we? Yes, go.", 1000),
            )
            .unwrap();
        store
            .save_block(id, &block(2, Source::Mic, "you", "Great.", 3000))
            .unwrap();
        let shown = || {
            store
                .meeting_transcript(id)
                .unwrap()
                .blocks
                .into_iter()
                .map(|b| (b.id, b.speaker_key, b.text, b.start_ms, b.end_ms))
                .collect::<Vec<_>>()
        };
        let row = |id: u64, speaker: &str, text: &str, start: u64, end: u64| {
            (id, speaker.to_string(), text.to_string(), start, end)
        };

        let second = store.split_block(id, 1, "Shall we? ", " Yes, go.").unwrap();
        assert_eq!(second.id, 3);
        store.move_block(id, second.id, "speaker-2").unwrap();
        // 9 of 17 characters come before the cut.
        assert_eq!(
            shown(),
            [
                row(1, "others", "Shall we?", 1000, 1529),
                row(3, "speaker-2", "Yes, go.", 1529, 2000),
                row(2, "you", "Great.", 3000, 4000),
            ]
        );
        let found = store
            .list_meetings(Some("shall we"), None, None, None, 0, 10)
            .unwrap();
        assert_eq!(found.meetings.len(), 1);

        assert!(store.split_block(id, 1, "", "Shall we?").is_err());
        assert!(store.split_block(id, 9, "a", "b").is_err());
        assert!(store.join_block(id, 1).is_err(), "nothing is above it");
        assert!(store.join_block(id, 9).is_err());

        assert_eq!(store.join_block(id, 3).unwrap().id, 1);
        assert_eq!(
            shown(),
            [
                row(1, "others", "Shall we? Yes, go.", 1000, 2000),
                row(2, "you", "Great.", 3000, 4000),
            ]
        );
    }

    #[test]
    fn meetings_are_tagged_filtered_and_found_by_tag() {
        let store = store();
        let tags = |list: &[&str]| list.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        let plan = store.start_meeting("Plan", &[Source::Mic], "").unwrap().id;
        let chat = store.start_meeting("Chat", &[Source::Mic], "").unwrap().id;
        assert_eq!(
            store
                .tag_meeting(plan, &tags(&["#Work", "work", " Q3  goals "]))
                .unwrap(),
            ["Work", "Q3 goals"]
        );
        store.tag_meeting(chat, &tags(&["friends"])).unwrap();
        assert!(store.tag_meeting(99, &tags(&["x"])).is_err());
        assert_eq!(
            store.meeting_tags().unwrap(),
            ["friends", "Q3 goals", "Work"]
        );

        let titles = |search: Option<&str>, tag: Option<&str>| {
            store
                .list_meetings(search, tag, None, None, 0, 10)
                .unwrap()
                .meetings
                .into_iter()
                .map(|m| m.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(None, Some("Work")), ["Plan"]);
        assert!(titles(None, Some("Wor")).is_empty());
        assert_eq!(titles(Some("#q3"), None), ["Plan"]);
        assert_eq!(titles(Some("chat"), Some("friends")), ["Chat"]);
        assert!(titles(Some("chat"), Some("Work")).is_empty());
        // No meeting has every word: the closest ones, still with the tag.
        assert_eq!(titles(Some("plan unheard"), Some("Work")), ["Plan"]);
        assert!(titles(Some("plan unheard"), Some("friends")).is_empty());

        let transcript = store.meeting_transcript(plan).unwrap();
        assert_eq!(transcript.tags, ["Work", "Q3 goals"]);
        assert!(store
            .meeting_markdown(&transcript)
            .unwrap()
            .contains("\n\nTags: Work, Q3 goals\n"));

        assert!(store.tag_meeting(plan, &[]).unwrap().is_empty());
        store.delete_meeting(chat).unwrap();
        assert!(store.meeting_tags().unwrap().is_empty());
    }

    #[test]
    fn retention_deletes_only_finished_meetings_older_than_its_days() {
        let store = store();
        let day = 24 * 60 * 60 * 1000;
        let done = store.start_meeting("Done", &[Source::Mic], "").unwrap();
        store
            .save_block(done.id, &block(1, Source::Mic, "you", "Hello", 0))
            .unwrap();
        store.end_meeting(done.id, &[], None).unwrap();
        let running = store.start_meeting("Running", &[Source::Mic], "").unwrap();
        let now = now_ms() + 100 * day;
        assert_eq!(
            store
                .apply_retention(now, Some(365), None, None)
                .unwrap()
                .meetings,
            0
        );
        assert_eq!(
            store
                .apply_retention(now, Some(90), None, None)
                .unwrap()
                .meetings,
            1
        );
        assert!(store.meeting_transcript(done.id).is_err());
        assert!(store.meeting_transcript(running.id).is_ok());
    }

    #[test]
    fn meetings_are_listed_from_a_day_back_and_counted_since_one() {
        let store = store();
        let day = 24 * 60 * 60 * 1000;
        let ids: Vec<i64> = [("First", 1), ("Second", 2), ("Third", 3)]
            .iter()
            .map(|(title, at)| {
                let id = store.start_meeting(title, &[Source::Mic], "").unwrap().id;
                store
                    .save_block(id, &block(1, Source::Mic, "you", "Budget talk", 0))
                    .unwrap();
                store
                    .with(|conn| {
                        Ok(conn.execute(
                            "UPDATE meetings SET started_at = ?2, ended_at = ?2 + 60000
                             WHERE id = ?1",
                            params![id, at * day],
                        )?)
                    })
                    .unwrap();
                id
            })
            .collect();
        let listed = |search: Option<&str>, before: i64| -> Vec<i64> {
            store
                .list_meetings(search, None, None, Some(before), 0, 10)
                .unwrap()
                .meetings
                .iter()
                .map(|m| m.id)
                .collect()
        };
        assert_eq!(listed(None, 3 * day), [ids[1], ids[0]]);
        assert_eq!(listed(Some("budget"), 2 * day), [ids[0]]);
        // The closest meetings follow the day too.
        assert_eq!(listed(Some("budget zebra"), 2 * day), [ids[0]]);
        assert!(listed(None, day).is_empty());

        let used = store.meeting_use(2 * day).unwrap();
        assert_eq!((used.meetings, used.ms), (2, 120_000));
        assert_eq!(store.meeting_use(4 * day).unwrap().meetings, 0);

        let text = store.meetings_markdown(&[ids[1], ids[0]]).unwrap();
        let at = |title: &str| text.find(title).unwrap();
        assert!(at("Second") < at("First"));
        assert!(!text.contains("Third"));
        let target = std::env::temp_dir().join(format!("vw-picked-{}", std::process::id()));
        let picked = [ids[0], ids[2]];
        assert_eq!(
            store
                .export_all_meetings(&target, None, Some(&picked))
                .unwrap(),
            2
        );
        std::fs::remove_dir_all(&target).unwrap();
    }

    #[test]
    fn naming_a_speaker_applies_to_the_whole_meeting_only() {
        let store = store();
        let first = store.start_meeting("Standup", &[Source::Mic], "").unwrap();
        let second = store.start_meeting("Review", &[Source::Mic], "").unwrap();
        store.name_speaker(first.id, "others", "  Priya  ").unwrap();
        let names = store.meeting_transcript(first.id).unwrap().names;
        assert_eq!(names.get("others").map(String::as_str), Some("Priya"));
        assert!(store
            .meeting_transcript(second.id)
            .unwrap()
            .names
            .is_empty());
        store.name_speaker(first.id, "others", " ").unwrap();
        assert!(store.meeting_transcript(first.id).unwrap().names.is_empty());
    }

    #[test]
    fn search_finds_a_meeting_by_title_or_spoken_words() {
        let store = store();
        let budget = store.start_meeting("Budget review", &[], "").unwrap();
        let launch = store.start_meeting("Weekly sync", &[], "").unwrap();
        store
            .save_block(
                launch.id,
                &block(
                    1,
                    Source::System,
                    "others",
                    "The launch moves to Friday.",
                    0,
                ),
            )
            .unwrap();
        let ids = |text: &str| -> Vec<i64> {
            store
                .list_meetings(Some(text), None, None, None, 0, 50)
                .unwrap()
                .meetings
                .into_iter()
                .map(|m| m.id)
                .collect()
        };
        assert_eq!(ids("budg"), vec![budget.id]);
        assert_eq!(ids("launch friday"), vec![launch.id]);
        assert!(ids("nothing").is_empty());
        // No meeting has these in one block; the one with more of them leads.
        assert_eq!(ids("budget launch friday"), vec![launch.id, budget.id]);
        assert_eq!(ids("when is the launch party"), vec![launch.id]);
        let all = store.list_meetings(None, None, None, None, 0, 1).unwrap();
        assert_eq!(all.meetings[0].id, launch.id, "newest first");
        assert!(all.has_more);
    }

    #[test]
    fn a_block_moves_to_another_speaker() {
        let store = store();
        let meeting = store.start_meeting("Plan", &[Source::System], "").unwrap();
        for id in 1..=2 {
            store
                .save_block(meeting.id, &block(id, Source::System, "others", "Hi.", id))
                .unwrap();
        }
        store.move_block(meeting.id, 2, "speaker-3").unwrap();
        let blocks = store.meeting_transcript(meeting.id).unwrap().blocks;
        assert_eq!(blocks[0].speaker_key, "others");
        assert_eq!(blocks[1].speaker_key, "speaker-3");
        assert_eq!(blocks[1].source, Source::System);
        assert!(store.move_block(meeting.id, 9, "you").is_err());
        for key in [
            "",
            "speaker-",
            "speaker-0",
            "speaker-03",
            "speaker-100",
            "Sam",
        ] {
            assert!(store.move_block(meeting.id, 1, key).is_err(), "{key}");
        }
    }

    #[test]
    fn names_from_earlier_meetings_are_known_latest_first() {
        let store = store();
        assert!(store.speaker_names().unwrap().is_empty());
        for names in [["Sam", "Kim"], ["Sam", "Ana"]] {
            let meeting = store.start_meeting("", &[Source::System], "").unwrap();
            for (key, name) in ["speaker-1", "speaker-2"].iter().zip(names) {
                store.name_speaker(meeting.id, key, name).unwrap();
            }
        }
        assert_eq!(store.speaker_names().unwrap(), ["Ana", "Sam", "Kim"]);
    }

    #[test]
    fn every_finished_meeting_is_exported() {
        let store = store();
        let dir = std::env::temp_dir().join(format!("vw-meetings-{}", std::process::id()));
        for (title, text) in [("Plan: A/B", "First."), ("Plan: A/B", "Second.")] {
            let meeting = store.start_meeting(title, &[Source::Mic], "").unwrap();
            store
                .save_block(meeting.id, &block(1, Source::Mic, "you", text, 1000))
                .unwrap();
            store
                .create_meeting_note(meeting.id, title, "Ask about it", &[])
                .unwrap();
            store.end_meeting(meeting.id, &[], None).unwrap();
        }
        store.start_meeting("Running", &[Source::Mic], "").unwrap();
        // Again replaces the copies instead of adding more.
        for _ in 0..2 {
            assert_eq!(store.export_all_meetings(&dir, None, None).unwrap(), 2);
        }
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        assert_eq!(files.len(), 2);
        let all: String = files
            .iter()
            .map(|file| std::fs::read_to_string(file).unwrap())
            .collect();
        for text in ["# Plan: A/B", "Ask about it", "First.", "Second."] {
            assert!(all.contains(text), "{text}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_corrected_block_is_saved_and_found() {
        let store = store();
        let meeting = store.start_meeting("Plan", &[Source::Mic], "").unwrap();
        for (id, text) in [(1, "Ask Priya about it."), (2, "Fine.")] {
            store
                .save_block(meeting.id, &block(id, Source::Mic, "you", text, id * 1000))
                .unwrap();
        }
        let saved = store
            .correct_block(meeting.id, 1, "  Ask Bria about it.\n")
            .unwrap();
        assert_eq!(saved, "Ask Bria about it.");
        let transcript = store.meeting_transcript(meeting.id).unwrap();
        assert_eq!(transcript.blocks[0].text, "Ask Bria about it.");
        assert_eq!(transcript.blocks[1].text, "Fine.");
        let found = |word| {
            store
                .list_meetings(Some(word), None, None, None, 0, 10)
                .unwrap()
                .meetings
                .len()
        };
        assert_eq!((found("bria"), found("priya")), (1, 0));
        assert!(store.correct_block(meeting.id, 1, " ").is_err());
        assert!(store.correct_block(meeting.id, 9, "x").is_err());
    }

    #[test]
    fn a_crash_left_meeting_is_closed_at_its_last_block() {
        let store = store();
        let meeting = store.start_meeting("Call", &[Source::Mic], "").unwrap();
        store
            .save_block(meeting.id, &block(1, Source::Mic, "you", "Testing.", 4000))
            .unwrap();
        assert_eq!(store.close_unfinished_meetings().unwrap(), 1);
        let transcript = store.meeting_transcript(meeting.id).unwrap();
        assert_eq!(transcript.meeting.ended_at, Some(meeting.started_at + 5000));
        assert!(transcript.blocks[0].is_final);
        assert_eq!(store.close_unfinished_meetings().unwrap(), 0);
    }

    #[test]
    fn marks_follow_their_words() {
        let store = store();
        let meeting = store.start_meeting("Call", &[Source::System], "").unwrap();
        assert_eq!(store.mark_latest_block(meeting.id).unwrap(), None);
        for (id, text, start_ms) in [(1, "One.", 0), (2, "Two.", 5_000), (3, "Three.", 9_000)] {
            store
                .save_block(
                    meeting.id,
                    &block(id, Source::System, "others", text, start_ms),
                )
                .unwrap();
        }
        let marks = || store.meeting_transcript(meeting.id).unwrap().marks;
        assert_eq!(store.mark_latest_block(meeting.id).unwrap(), Some(3));
        store.mark_block(meeting.id, 1, true).unwrap();
        store.mark_block(meeting.id, 1, true).unwrap();
        assert_eq!(marks(), [1, 3]);
        assert!(store.mark_block(meeting.id, 9, true).is_err());
        // Joined to the one above, the mark goes there; deleted, it is gone.
        store.join_block(meeting.id, 3).unwrap();
        assert_eq!(marks(), [1, 2]);
        store.join_block(meeting.id, 2).unwrap();
        assert_eq!(marks(), [1]);
        let transcript = store.meeting_transcript(meeting.id).unwrap();
        let text = store.meeting_markdown(&transcript).unwrap();
        assert!(text.contains("**Others** [0:00] \u{2605}\n"), "{text}");
        store.mark_block(meeting.id, 1, false).unwrap();
        assert!(marks().is_empty());
        store.mark_block(meeting.id, 1, true).unwrap();
        store.remove_block(meeting.id, 1).unwrap();
        assert!(marks().is_empty());
        store.delete_meeting(meeting.id).unwrap();
    }

    #[test]
    fn a_recording_opened_as_a_meeting_is_as_long_as_the_recording() {
        let store = store();
        let meeting = store
            .start_meeting("Interview", &[Source::System], "")
            .unwrap();
        let ended = store.end_meeting(meeting.id, &[], Some(90_000)).unwrap();
        assert_eq!(ended.ended_at, Some(ended.started_at + 90_000));
    }

    #[test]
    fn ending_records_gaps_and_deleting_removes_everything() {
        let store = store();
        let meeting = store.start_meeting("Call", &[Source::System], "").unwrap();
        store
            .save_block(meeting.id, &block(1, Source::System, "others", "Hello.", 0))
            .unwrap();
        let gap = Gap {
            source: Source::System,
            start_ms: 10_000,
            end_ms: 12_000,
            reason: "device changed".into(),
        };
        let ended = store.end_meeting(meeting.id, &[gap.clone()], None).unwrap();
        assert_eq!(ended.gaps, vec![gap]);
        assert!(ended.ended_at.is_some());
        store.delete_meeting(meeting.id).unwrap();
        assert!(store.meeting_transcript(meeting.id).is_err());
        assert!(store
            .list_meetings(Some("hello"), None, None, None, 0, 10)
            .unwrap()
            .meetings
            .is_empty());
    }
}
