//! The trash for meetings, in `notes.db`: a meeting in it is in no list, search,
//! folder count or export until it is restored, and only from here is it
//! deleted for good.

use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::meetings::get_meeting;
use super::notes::{now_ms, NotesStore};

/// Not a migration, so an older app version can still open the database; it
/// lists these meetings with the others.
pub const TRASH_TABLE: &str = "CREATE TABLE IF NOT EXISTS meeting_trash (
    meeting_id INTEGER PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
    deleted_at INTEGER NOT NULL
);";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct TrashedMeeting {
    pub id: i64,
    pub title: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub deleted_at: i64,
}

impl NotesStore {
    /// Moves meetings to the trash; all of them or, if one is not there, none.
    pub fn trash_meetings(&self, ids: &[i64]) -> Result<()> {
        self.with(|conn| {
            let tx = conn.transaction()?;
            let now = now_ms();
            for id in ids {
                get_meeting(&tx, *id)?;
                tx.execute(
                    "INSERT OR IGNORE INTO meeting_trash (meeting_id, deleted_at) VALUES (?1, ?2)",
                    params![id, now],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Takes meetings back out of the trash, into the folders they were in;
    /// all of them or, if one is gone, none.
    pub fn restore_meetings(&self, ids: &[i64]) -> Result<()> {
        self.each_trashed(ids, "DELETE FROM meeting_trash WHERE meeting_id = ?1")
    }

    /// Deletes meetings in the trash for good, with their blocks and speaker
    /// names; all of them or none.
    pub fn delete_trashed_meetings(&self, ids: &[i64]) -> Result<()> {
        self.each_trashed(
            ids,
            "DELETE FROM meetings
             WHERE id = ?1 AND id IN (SELECT meeting_id FROM meeting_trash)",
        )
    }

    /// The meetings in the trash, the last deleted first.
    pub fn trashed_meetings(&self) -> Result<Vec<TrashedMeeting>> {
        self.with(|conn| {
            let found = conn
                .prepare(
                    "SELECT m.id, m.title, m.started_at, m.ended_at, t.deleted_at
                     FROM meeting_trash t JOIN meetings m ON m.id = t.meeting_id
                     ORDER BY t.deleted_at DESC, m.started_at DESC, m.id DESC",
                )?
                .query_map([], |row| {
                    Ok(TrashedMeeting {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        started_at: row.get(2)?,
                        ended_at: row.get(3)?,
                        deleted_at: row.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(found)
        })
    }

    fn each_trashed(&self, ids: &[i64], sql: &str) -> Result<()> {
        self.with(|conn| {
            let tx = conn.transaction()?;
            for id in ids {
                if tx.execute(sql, [id])? == 0 {
                    return Err(anyhow!("Meeting {id} is not in the trash"));
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    #[cfg(test)]
    pub fn delete_meeting(&self, id: i64) -> Result<()> {
        self.trash_meetings(&[id])?;
        self.delete_trashed_meetings(&[id])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting::blocks::{Block, Source};
    use std::path::PathBuf;

    const DAY: i64 = 24 * 60 * 60 * 1000;

    fn store() -> NotesStore {
        NotesStore::new(PathBuf::from(":memory:"))
    }

    fn meeting(store: &NotesStore, title: &str, words: &str) -> i64 {
        let id = store.start_meeting(title, &[Source::Mic], "").unwrap().id;
        let block = Block {
            id: 1,
            source: Source::Mic,
            speaker_key: "you".into(),
            text: words.into(),
            start_ms: 0,
            end_ms: 1000,
            is_final: true,
        };
        store.save_block(id, &block).unwrap();
        store.end_meeting(id, &[], Some(60_000)).unwrap();
        id
    }

    fn found(store: &NotesStore, search: Option<&str>) -> Vec<i64> {
        store
            .list_meetings(search, None, None, None, 0, 10)
            .unwrap()
            .meetings
            .iter()
            .map(|m| m.id)
            .collect()
    }

    #[test]
    fn a_meeting_in_the_trash_is_nowhere_else_until_it_is_restored() {
        let store = store();
        let plan = meeting(&store, "Plan", "The zebra budget is due");
        let chat = meeting(&store, "Chat", "Nothing about the budget");
        let work = store.create_meeting_folder("Work").unwrap().id;
        store.file_meetings(&[plan], Some(work)).unwrap();
        store.tag_meeting(plan, &["Q3".to_string()]).unwrap();
        store.name_speaker(plan, "you", "Ana").unwrap();

        store.trash_meetings(&[plan]).unwrap();
        // Twice is no error: the first time counts.
        store.trash_meetings(&[plan]).unwrap();
        assert_eq!(found(&store, None), [chat]);
        assert!(found(&store, Some("zebra")).is_empty());
        assert!(found(&store, Some("Plan")).is_empty());
        assert!(found(&store, Some("Q3")).is_empty());
        // No meeting left has both words, so the closest one is found.
        assert_eq!(found(&store, Some("zebra budget")), [chat]);
        assert!(store.meeting_tags().unwrap().is_empty());
        assert!(store.speaker_names().unwrap().is_empty());
        let folders = store.meeting_folders().unwrap();
        assert_eq!((folders.folders[0].meetings, folders.folders[0].ms), (0, 0));
        assert_eq!((folders.loose, folders.trashed), (1, 1));
        let titles: Vec<_> = store
            .meeting_titles()
            .unwrap()
            .into_iter()
            .map(|t| t.title)
            .collect();
        assert_eq!(titles, ["Chat"]);
        assert_eq!(store.meeting_use(0).unwrap().meetings, 1);
        let target = std::env::temp_dir().join(format!("vw-trash-{}", std::process::id()));
        assert_eq!(store.export_all_meetings(&target, None, None).unwrap(), 1);
        std::fs::remove_dir_all(&target).unwrap();

        let trashed = store.trashed_meetings().unwrap();
        assert_eq!(trashed.len(), 1);
        assert_eq!((trashed[0].id, trashed[0].title.as_str()), (plan, "Plan"));

        store.restore_meetings(&[plan]).unwrap();
        assert!(store.trashed_meetings().unwrap().is_empty());
        assert_eq!(found(&store, Some("zebra")), [plan]);
        let folders = store.meeting_folders().unwrap();
        assert_eq!((folders.folders[0].meetings, folders.trashed), (1, 0));
    }

    #[test]
    fn only_meetings_in_the_trash_are_deleted_for_good() {
        let store = store();
        let plan = meeting(&store, "Plan", "Hello");
        let chat = meeting(&store, "Chat", "Hello");
        assert!(store.delete_trashed_meetings(&[plan]).is_err());
        assert!(store.restore_meetings(&[plan]).is_err());
        assert!(store.trash_meetings(&[plan, 99]).is_err());
        assert_eq!(found(&store, None).len(), 2, "one missing moves none");

        store.trash_meetings(&[plan]).unwrap();
        assert!(store.delete_trashed_meetings(&[plan, chat]).is_err());
        assert!(store.meeting_transcript(plan).is_ok(), "all or none");
        store.delete_trashed_meetings(&[plan]).unwrap();
        assert!(store.meeting_transcript(plan).is_err());
        assert!(store.trashed_meetings().unwrap().is_empty());
        assert_eq!(found(&store, None), [chat]);
    }

    #[test]
    fn the_trash_is_emptied_after_its_days() {
        let store = store();
        let plan = meeting(&store, "Plan", "Hello");
        let chat = meeting(&store, "Chat", "Hello");
        store.trash_meetings(&[plan]).unwrap();
        let removed = |days: i64, trash: Option<i64>| {
            store
                .apply_retention(now_ms() + days * DAY, None, None, trash)
                .unwrap()
                .meetings
        };
        assert_eq!(removed(100, None), 0);
        assert_eq!(removed(6, Some(7)), 0);
        assert_eq!(removed(8, Some(7)), 1);
        assert!(store.meeting_transcript(plan).is_err());
        assert_eq!(found(&store, None), [chat]);
    }
}
