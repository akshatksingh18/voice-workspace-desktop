use anyhow::{anyhow, Result};
use chrono::{DateTime, Local, Utc};
use log::{debug, error, info, warn};
use rusqlite::{params, Connection, OptionalExtension};
use rusqlite_migration::{MigrationDefinitionError, Migrations, M};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

/// Database migrations for transcription history.
/// Each migration is applied in order. The library tracks which migrations
/// have been applied using SQLite's user_version pragma.
///
/// Note: For users upgrading from tauri-plugin-sql, migrate_from_tauri_plugin_sql()
/// converts the old _sqlx_migrations table tracking to the user_version pragma,
/// ensuring migrations don't re-run on existing databases.
static MIGRATIONS: &[M] = &[
    M::up(
        "CREATE TABLE IF NOT EXISTS transcription_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            file_name TEXT NOT NULL,
            timestamp INTEGER NOT NULL,
            saved BOOLEAN NOT NULL DEFAULT 0,
            title TEXT NOT NULL,
            transcription_text TEXT NOT NULL
        );",
    ),
    M::up("ALTER TABLE transcription_history ADD COLUMN post_processed_text TEXT;"),
    M::up("ALTER TABLE transcription_history ADD COLUMN post_process_prompt TEXT;"),
    M::up("ALTER TABLE transcription_history ADD COLUMN post_process_requested BOOLEAN NOT NULL DEFAULT 0;"),
];

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct PaginatedHistory {
    pub entries: Vec<HistoryEntry>,
    pub has_more: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(tag = "action")]
pub enum HistoryUpdatePayload {
    #[serde(rename = "added")]
    Added { entry: HistoryEntry },
    #[serde(rename = "updated")]
    Updated { entry: HistoryEntry },
    #[serde(rename = "deleted")]
    Deleted { id: i64 },
    #[serde(rename = "toggled")]
    Toggled { id: i64 },
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct HistoryEntry {
    pub id: i64,
    pub file_name: String,
    pub timestamp: i64,
    pub saved: bool,
    pub title: String,
    pub transcription_text: String,
    pub post_processed_text: Option<String>,
    pub post_process_prompt: Option<String>,
    pub post_process_requested: bool,
    /// The name of the file this entry was transcribed from; `None` for a
    /// dictation.
    pub source_name: Option<String>,
    /// What the app first wrote, when Spoken Corrections or an edit in
    /// History changed it.
    pub uncorrected_text: Option<String>,
    /// The program a dictation was pasted into ("Slack", "WINWORD"), as
    /// read when it stopped (Windows only; `None` for files and notes).
    pub app_name: Option<String>,
}

/// History entries as Markdown, in the order given (the page's newest
/// first): a heading per entry with its local date and time, the file it was
/// transcribed from and whether it is saved, then the text it delivered.
/// Entries without text are left out. Returns the Markdown and how many
/// entries it holds.
pub fn history_markdown(entries: &[HistoryEntry], utc_offset_seconds: i64) -> (String, u32) {
    let mut out = String::from("# Voice Workspace history\n");
    let mut count = 0u32;
    for entry in entries {
        let text = entry
            .post_processed_text
            .as_deref()
            .unwrap_or(&entry.transcription_text)
            .trim();
        if text.is_empty() {
            continue;
        }
        let when = chrono::DateTime::from_timestamp(entry.timestamp + utc_offset_seconds, 0)
            .map(|time| time.naive_utc().format("%B %-d, %Y, %-I:%M %p").to_string())
            .unwrap_or_default();
        out.push_str("\n## ");
        out.push_str(&when);
        if let Some(source) = &entry.source_name {
            out.push_str(" · ");
            out.push_str(source);
        }
        if let Some(app) = &entry.app_name {
            out.push_str(" · in ");
            out.push_str(app);
        }
        if entry.saved {
            out.push_str(" · saved");
        }
        out.push_str("\n\n");
        out.push_str(text);
        out.push('\n');
        count += 1;
    }
    (out, count)
}

/// Dictation counts for the Status panel.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type, PartialEq)]
pub struct UsageStats {
    pub dictations: u32,
    pub words: u32,
    /// Words in the seven days before these, up to the same time of day.
    /// `None` when History does not reach back past them, so a deleted
    /// dictation never passes for a quiet week.
    pub previous_words: Option<u32>,
    /// Words on each of the last seven local days, oldest first, today last.
    pub daily_words: Vec<u32>,
    /// Speaking speed over the dictations whose recordings are still kept,
    /// once they add up to at least half a minute; pauses count as time.
    pub words_per_minute: Option<u32>,
    /// The programs dictated into most this week, by words, most first (at
    /// most `TOP_APPS`); dictations without a program name are left out.
    pub top_apps: Vec<AppWords>,
}

/// Words dictated into one program, as History names it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type, PartialEq)]
pub struct AppWords {
    pub name: String,
    pub words: u32,
}

/// Days the Status panel's week covers, today included.
pub const USAGE_WEEK_DAYS: i64 = 7;
/// How many programs the week lists.
const TOP_APPS: usize = 3;
/// Speed is shown only once the timed recordings add up to this many seconds.
const MIN_TIMED_SECONDS: f64 = 30.0;

/// All-time words and the run of days with a dictation, for the Status panel.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type, PartialEq)]
pub struct UsageTotals {
    /// Dictations History still keeps (transcribed files are not counted).
    pub dictations: u32,
    /// Words in every dictation History still keeps.
    pub words: u32,
    /// Days in a row with a dictation, ending today, or yesterday when there
    /// is none yet today.
    pub streak_days: u32,
}

const DAY_SECONDS: i64 = 24 * 60 * 60;

/// Consecutive days back from `today` (or from yesterday when today has none).
fn day_streak(days: &std::collections::BTreeSet<i64>, today: i64) -> u32 {
    let mut day = if days.contains(&today) {
        today
    } else {
        today - 1
    };
    let mut streak = 0;
    while days.contains(&day) {
        streak += 1;
        day -= 1;
    }
    streak
}

pub struct HistoryManager {
    app_handle: AppHandle,
    recordings_dir: PathBuf,
    db_path: PathBuf,
}

impl HistoryManager {
    pub fn new(app_handle: &AppHandle) -> Result<Self> {
        // Create recordings directory in app data dir
        let app_data_dir = crate::portable::app_data_dir(app_handle)?;
        let recordings_dir = app_data_dir.join("recordings");
        let db_path = app_data_dir.join("history.db");

        // Ensure recordings directory exists
        if !recordings_dir.exists() {
            fs::create_dir_all(&recordings_dir)?;
            debug!("Created recordings directory: {:?}", recordings_dir);
        }
        // History plays recordings through the asset protocol; it may read
        // this folder only (the config allows nothing else).
        if let Err(e) = app_handle
            .asset_protocol_scope()
            .allow_directory(&recordings_dir, false)
        {
            error!("Could not allow History to play recordings: {e}");
        }

        let manager = Self {
            app_handle: app_handle.clone(),
            recordings_dir,
            db_path,
        };

        // Initialize database and run migrations synchronously
        manager.init_database()?;

        Ok(manager)
    }

    fn init_database(&self) -> Result<()> {
        info!("Initializing database at {:?}", self.db_path);

        let mut conn = Connection::open(&self.db_path)?;

        // Handle migration from tauri-plugin-sql to rusqlite_migration
        // tauri-plugin-sql used _sqlx_migrations table, rusqlite_migration uses user_version pragma
        self.migrate_from_tauri_plugin_sql(&conn)?;

        // Validate migrations in debug builds
        #[cfg(debug_assertions)]
        Migrations::new(MIGRATIONS.to_vec())
            .validate()
            .expect("Invalid migrations");

        // Get current version before migration
        let version_before: i32 =
            conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        debug!("Database version before migration: {}", version_before);

        Self::apply_migrations(&mut conn)?;

        // Get version after migration
        let version_after: i32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;

        if version_after > version_before {
            info!(
                "Database migrated from version {} to {}",
                version_before, version_after
            );
        } else {
            debug!("Database already at latest version {}", version_after);
        }

        Ok(())
    }

    /// Bring the schema up to date. A newer Handy's database opens as is:
    /// migrations only add columns, and every query names its columns.
    fn apply_migrations(conn: &mut Connection) -> Result<()> {
        match Migrations::new(MIGRATIONS.to_vec()).to_latest(conn) {
            Err(rusqlite_migration::Error::MigrationDefinition(
                MigrationDefinitionError::DatabaseTooFarAhead,
            )) => {
                warn!("history.db is from a newer version of Handy; opening it without migrating")
            }
            other => other?,
        }

        // Not a migration: a higher user_version makes released builds refuse
        // the database, while an extra nullable column is invisible to them.
        if !Self::has_column(conn, "source_name")? {
            conn.execute(
                "ALTER TABLE transcription_history ADD COLUMN source_name TEXT",
                [],
            )?;
            info!("Added the source_name column to transcription history");
        }
        if !Self::has_column(conn, "uncorrected_text")? {
            conn.execute(
                "ALTER TABLE transcription_history ADD COLUMN uncorrected_text TEXT",
                [],
            )?;
            info!("Added the uncorrected_text column to transcription history");
        }
        if !Self::has_column(conn, "app_name")? {
            conn.execute(
                "ALTER TABLE transcription_history ADD COLUMN app_name TEXT",
                [],
            )?;
            info!("Added the app_name column to transcription history");
        }

        Ok(())
    }

    fn has_column(conn: &Connection, name: &str) -> Result<bool> {
        Ok(conn.query_row(
            "SELECT COUNT(*) > 0 FROM pragma_table_info('transcription_history') WHERE name = ?1",
            [name],
            |row| row.get(0),
        )?)
    }

    /// Migrate from tauri-plugin-sql's migration tracking to rusqlite_migration's.
    /// tauri-plugin-sql used a _sqlx_migrations table, while rusqlite_migration uses
    /// SQLite's user_version pragma. This function checks if the old system was in use
    /// and sets the user_version accordingly so migrations don't re-run.
    fn migrate_from_tauri_plugin_sql(&self, conn: &Connection) -> Result<()> {
        // Check if the old _sqlx_migrations table exists
        let has_sqlx_migrations: bool = conn
            .query_row(
                "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type='table' AND name='_sqlx_migrations'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(false);

        if !has_sqlx_migrations {
            return Ok(());
        }

        // Check current user_version
        let current_version: i32 =
            conn.pragma_query_value(None, "user_version", |row| row.get(0))?;

        if current_version > 0 {
            // Already migrated to rusqlite_migration system
            return Ok(());
        }

        // Get the highest version from the old migrations table
        let old_version: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations WHERE success = 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        if old_version > 0 {
            info!(
                "Migrating from tauri-plugin-sql (version {}) to rusqlite_migration",
                old_version
            );

            // Set user_version to match the old migration state
            conn.pragma_update(None, "user_version", old_version)?;

            // Optionally drop the old migrations table (keeping it doesn't hurt)
            // conn.execute("DROP TABLE IF EXISTS _sqlx_migrations", [])?;

            info!(
                "Migration tracking converted: user_version set to {}",
                old_version
            );
        }

        Ok(())
    }

    fn get_connection(&self) -> Result<Connection> {
        let conn = Connection::open(&self.db_path)?;
        // Deleted entries are overwritten in the file, not only unlinked.
        conn.pragma_update(None, "secure_delete", true)?;
        Ok(conn)
    }

    fn map_history_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryEntry> {
        Ok(HistoryEntry {
            id: row.get("id")?,
            file_name: row.get("file_name")?,
            timestamp: row.get("timestamp")?,
            saved: row.get("saved")?,
            title: row.get("title")?,
            transcription_text: row.get("transcription_text")?,
            post_processed_text: row.get("post_processed_text")?,
            post_process_prompt: row.get("post_process_prompt")?,
            post_process_requested: row.get("post_process_requested")?,
            source_name: row.get("source_name")?,
            uncorrected_text: row.get("uncorrected_text")?,
            app_name: row.get("app_name")?,
        })
    }

    pub fn recordings_dir(&self) -> &std::path::Path {
        &self.recordings_dir
    }

    /// Save a new history entry to the database.
    /// The WAV file should already have been written to the recordings directory.
    pub fn save_entry(
        &self,
        file_name: String,
        transcription_text: String,
        uncorrected_text: Option<String>,
        post_process_requested: bool,
        post_processed_text: Option<String>,
        post_process_prompt: Option<String>,
        app_name: Option<String>,
    ) -> Result<HistoryEntry> {
        let entry = self.insert_entry(HistoryEntry {
            id: 0,
            file_name,
            timestamp: Utc::now().timestamp(),
            saved: false,
            title: String::new(),
            transcription_text,
            post_processed_text,
            post_process_prompt,
            post_process_requested,
            source_name: None,
            uncorrected_text,
            app_name,
        })?;

        self.cleanup_old_entries()?;

        Ok(entry)
    }

    /// Saves the audio of a dictation that a crash cut off, without text.
    pub fn save_recovered(&self, samples: &[f32]) -> Result<HistoryEntry> {
        let file_name = format!("handy-{}-recovered.wav", Utc::now().timestamp_millis());
        crate::audio_toolkit::save_wav_file(self.recordings_dir.join(&file_name), samples)?;
        self.save_entry(file_name, String::new(), None, false, None, None, None)
    }

    /// Save the entry for a file whose audio is already at `file_name`.
    /// Retention never removes it (only deleting it does); never
    /// post-processed.
    pub fn save_file_entry(&self, file_name: String, source_name: String) -> Result<HistoryEntry> {
        self.insert_entry(HistoryEntry {
            id: 0,
            file_name,
            timestamp: Utc::now().timestamp(),
            saved: false,
            title: String::new(),
            transcription_text: String::new(),
            post_processed_text: None,
            post_process_prompt: None,
            post_process_requested: false,
            source_name: Some(source_name),
            uncorrected_text: None,
            app_name: None,
        })
    }

    /// Insert `entry`, filling in its id and title, and announce it.
    fn insert_entry(&self, mut entry: HistoryEntry) -> Result<HistoryEntry> {
        entry.title = self.format_timestamp_title(entry.timestamp);

        let conn = self.get_connection()?;
        conn.execute(
            "INSERT INTO transcription_history (
                file_name,
                timestamp,
                saved,
                title,
                transcription_text,
                post_processed_text,
                post_process_prompt,
                post_process_requested,
                source_name,
                uncorrected_text,
                app_name
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                &entry.file_name,
                entry.timestamp,
                entry.saved,
                &entry.title,
                &entry.transcription_text,
                &entry.post_processed_text,
                &entry.post_process_prompt,
                entry.post_process_requested,
                &entry.source_name,
                &entry.uncorrected_text,
                &entry.app_name,
            ],
        )?;
        entry.id = conn.last_insert_rowid();

        debug!("Saved history entry with id {}", entry.id);

        // Emit typed event for real-time frontend updates
        if let Err(e) = (HistoryUpdatePayload::Added {
            entry: entry.clone(),
        })
        .emit(&self.app_handle)
        {
            error!("Failed to emit history-updated event: {}", e);
        }
        crate::tray::update_tray_menu(&self.app_handle);

        Ok(entry)
    }

    /// Update an existing history entry with new transcription results (used by retry).
    pub fn update_transcription(
        &self,
        id: i64,
        transcription_text: String,
        uncorrected_text: Option<String>,
        post_processed_text: Option<String>,
        post_process_prompt: Option<String>,
    ) -> Result<HistoryEntry> {
        let conn = self.get_connection()?;
        let updated = conn.execute(
            "UPDATE transcription_history
             SET transcription_text = ?1,
                 post_processed_text = ?2,
                 post_process_prompt = ?3,
                 uncorrected_text = ?4
             WHERE id = ?5",
            params![
                transcription_text,
                post_processed_text,
                post_process_prompt,
                uncorrected_text,
                id
            ],
        )?;

        if updated == 0 {
            return Err(anyhow!("History entry {} not found", id));
        }

        let entry = conn
            .query_row(
                "SELECT id, file_name, timestamp, saved, title, transcription_text, post_processed_text, post_process_prompt, post_process_requested, source_name, uncorrected_text, app_name
                 FROM transcription_history WHERE id = ?1",
                params![id],
                Self::map_history_entry,
            )?;

        debug!("Updated transcription for history entry {}", id);

        if let Err(e) = (HistoryUpdatePayload::Updated {
            entry: entry.clone(),
        })
        .emit(&self.app_handle)
        {
            error!("Failed to emit history-updated event: {}", e);
        }
        crate::tray::update_tray_menu(&self.app_handle);

        Ok(entry)
    }

    pub fn cleanup_old_entries(&self) -> Result<()> {
        let retention_period = crate::settings::get_recording_retention_period(&self.app_handle);

        match retention_period {
            crate::settings::RecordingRetentionPeriod::Never => {
                // Don't delete anything
                Ok(())
            }
            crate::settings::RecordingRetentionPeriod::PreserveLimit => {
                // Use the old count-based logic with history_limit
                let limit = crate::settings::get_history_limit(&self.app_handle);
                self.cleanup_by_count(limit)
            }
            _ => {
                // Use time-based logic
                self.cleanup_by_time(retention_period)
            }
        }
    }

    fn delete_entries_and_files(&self, entries: &[(i64, String)]) -> Result<usize> {
        if entries.is_empty() {
            return Ok(0);
        }

        let conn = self.get_connection()?;
        let mut deleted_count = 0;

        for (id, file_name) in entries {
            // Delete database entry
            conn.execute(
                "DELETE FROM transcription_history WHERE id = ?1",
                params![id],
            )?;

            // Delete WAV file
            let file_path = self.recordings_dir.join(file_name);
            if file_path.exists() {
                if let Err(e) = fs::remove_file(&file_path) {
                    error!("Failed to delete WAV file {}: {}", file_name, e);
                } else {
                    debug!("Deleted old WAV file: {}", file_name);
                    deleted_count += 1;
                }
            }
        }

        crate::tray::update_tray_menu(&self.app_handle);

        Ok(deleted_count)
    }

    fn cleanup_by_count(&self, limit: usize) -> Result<()> {
        let conn = self.get_connection()?;

        // Unsaved dictations, newest first. Transcribed files are only ever
        // deleted explicitly, and don't count toward the limit.
        let mut stmt = conn.prepare(
            "SELECT id, file_name FROM transcription_history WHERE saved = 0 AND source_name IS NULL ORDER BY timestamp DESC"
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>("id")?, row.get::<_, String>("file_name")?))
        })?;

        let mut entries: Vec<(i64, String)> = Vec::new();
        for row in rows {
            entries.push(row?);
        }

        if entries.len() > limit {
            let entries_to_delete = &entries[limit..];
            let deleted_count = self.delete_entries_and_files(entries_to_delete)?;

            if deleted_count > 0 {
                debug!("Cleaned up {} old history entries by count", deleted_count);
            }
        }

        Ok(())
    }

    fn cleanup_by_time(
        &self,
        retention_period: crate::settings::RecordingRetentionPeriod,
    ) -> Result<()> {
        let conn = self.get_connection()?;

        // Calculate cutoff timestamp (current time minus retention period)
        let now = Utc::now().timestamp();
        let cutoff_timestamp = match retention_period {
            crate::settings::RecordingRetentionPeriod::Days3 => now - (3 * 24 * 60 * 60), // 3 days in seconds
            crate::settings::RecordingRetentionPeriod::Weeks2 => now - (2 * 7 * 24 * 60 * 60), // 2 weeks in seconds
            crate::settings::RecordingRetentionPeriod::Months3 => now - (3 * 30 * 24 * 60 * 60), // 3 months in seconds (approximate)
            _ => unreachable!("Should not reach here"),
        };

        // Unsaved dictations older than the cutoff; transcribed files are only
        // ever deleted explicitly.
        let mut stmt = conn.prepare(
            "SELECT id, file_name FROM transcription_history WHERE saved = 0 AND source_name IS NULL AND timestamp < ?1",
        )?;

        let rows = stmt.query_map(params![cutoff_timestamp], |row| {
            Ok((row.get::<_, i64>("id")?, row.get::<_, String>("file_name")?))
        })?;

        let mut entries_to_delete: Vec<(i64, String)> = Vec::new();
        for row in rows {
            entries_to_delete.push(row?);
        }

        let deleted_count = self.delete_entries_and_files(&entries_to_delete)?;

        if deleted_count > 0 {
            debug!(
                "Cleaned up {} old history entries based on retention period",
                deleted_count
            );
        }

        Ok(())
    }

    pub async fn get_history_entries(
        &self,
        cursor: Option<i64>,
        limit: Option<usize>,
        search: Option<String>,
        saved_only: bool,
    ) -> Result<PaginatedHistory> {
        let conn = self.get_connection()?;
        Self::query_history_page(&conn, cursor, limit, search.as_deref(), saved_only)
    }

    /// Every entry the History page shows for this search and Saved filter,
    /// newest first.
    pub fn matching_entries(
        &self,
        search: Option<&str>,
        saved_only: bool,
    ) -> Result<Vec<HistoryEntry>> {
        let conn = self.get_connection()?;
        Ok(Self::query_history_page(&conn, None, None, search, saved_only)?.entries)
    }

    /// Replace the text an entry delivered with the user's fix. The text the
    /// app first wrote is kept in `uncorrected_text` (unless it already holds
    /// one), so History can still show what was said.
    pub fn edit_entry_text(&self, id: i64, text: &str) -> Result<HistoryEntry> {
        let conn = self.get_connection()?;
        let entry = Self::edit_entry_text_with_conn(&conn, id, text)?;
        debug!("Edited the text of history entry {}", id);
        if let Err(e) = (HistoryUpdatePayload::Updated {
            entry: entry.clone(),
        })
        .emit(&self.app_handle)
        {
            error!("Failed to emit history-updated event: {}", e);
        }
        crate::tray::update_tray_menu(&self.app_handle);
        Ok(entry)
    }

    fn edit_entry_text_with_conn(conn: &Connection, id: i64, text: &str) -> Result<HistoryEntry> {
        let text = text.trim();
        if text.is_empty() {
            return Err(anyhow!("The text cannot be empty"));
        }
        // SQLite evaluates every SET expression against the old row.
        let updated = conn.execute(
            "UPDATE transcription_history
             SET uncorrected_text = COALESCE(uncorrected_text,
                     COALESCE(post_processed_text, transcription_text)),
                 post_processed_text = CASE WHEN post_processed_text IS NULL
                     THEN NULL ELSE ?1 END,
                 transcription_text = CASE WHEN post_processed_text IS NULL
                     THEN ?1 ELSE transcription_text END
             WHERE id = ?2 AND transcription_text != ''
               AND COALESCE(post_processed_text, transcription_text) != ?1",
            params![text, id],
        )?;
        let entry = conn
            .query_row(
                "SELECT id, file_name, timestamp, saved, title, transcription_text, post_processed_text, post_process_prompt, post_process_requested, source_name, uncorrected_text, app_name
                 FROM transcription_history WHERE id = ?1",
                params![id],
                Self::map_history_entry,
            )
            .optional()?
            .ok_or_else(|| anyhow!("History entry {} not found", id))?;
        if updated == 0 && entry.transcription_text.is_empty() {
            return Err(anyhow!("History entry {} has no text to edit", id));
        }
        Ok(entry)
    }

    /// Dictations (not file transcripts) of the last seven local days and the
    /// words they delivered; only what History still keeps counts. `duration_of` gives a
    /// recording's length in seconds from its file name, if it is still kept.
    pub fn usage_week(
        &self,
        now: i64,
        utc_offset_seconds: i64,
        duration_of: impl Fn(&str) -> Option<f64>,
    ) -> Result<UsageStats> {
        let conn = self.get_connection()?;
        Self::usage_week_with_conn(&conn, now, utc_offset_seconds, duration_of)
    }

    fn usage_week_with_conn(
        conn: &Connection,
        now: i64,
        utc_offset_seconds: i64,
        duration_of: impl Fn(&str) -> Option<f64>,
    ) -> Result<UsageStats> {
        let first_day = (now + utc_offset_seconds).div_euclid(DAY_SECONDS) - (USAGE_WEEK_DAYS - 1);
        let since = first_day * DAY_SECONDS - utc_offset_seconds;
        let mut stmt = conn.prepare(
            "SELECT timestamp, COALESCE(post_processed_text, transcription_text), file_name,
                    app_name
             FROM transcription_history
             WHERE timestamp >= ?1 AND source_name IS NULL AND transcription_text != ''",
        )?;
        let rows = stmt.query_map(params![since], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        // Keyed case-insensitively; the first spelling seen is shown.
        let mut apps: std::collections::HashMap<String, AppWords> =
            std::collections::HashMap::new();
        let mut stats = UsageStats {
            daily_words: vec![0; USAGE_WEEK_DAYS as usize],
            ..Default::default()
        };
        let (mut timed_words, mut timed_seconds) = (0u64, 0f64);
        for row in rows {
            let (timestamp, text, file_name, app_name) = row?;
            let words = text.split_whitespace().count() as u32;
            if let Some(name) = app_name.filter(|name| !name.trim().is_empty()) {
                let app = apps
                    .entry(name.to_lowercase())
                    .or_insert(AppWords { name, words: 0 });
                app.words = app.words.saturating_add(words);
            }
            stats.dictations += 1;
            stats.words = stats.words.saturating_add(words);
            let day = (timestamp + utc_offset_seconds).div_euclid(DAY_SECONDS) - first_day;
            if let Some(slot) = usize::try_from(day)
                .ok()
                .and_then(|day| stats.daily_words.get_mut(day))
            {
                *slot = slot.saturating_add(words);
            }
            if let Some(seconds) = duration_of(&file_name).filter(|s| *s >= 1.0) {
                timed_words += u64::from(words);
                timed_seconds += seconds;
            }
        }
        if timed_seconds >= MIN_TIMED_SECONDS {
            stats.words_per_minute =
                Some((timed_words as f64 * 60.0 / timed_seconds).round() as u32);
        }
        let mut apps: Vec<AppWords> = apps.into_values().filter(|app| app.words > 0).collect();
        apps.sort_by(|a, b| {
            b.words
                .cmp(&a.words)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        apps.truncate(TOP_APPS);
        stats.top_apps = apps;
        stats.previous_words = Self::words_between(
            conn,
            since - USAGE_WEEK_DAYS * DAY_SECONDS,
            now - USAGE_WEEK_DAYS * DAY_SECONDS,
        )?;
        Ok(stats)
    }

    /// Words dictated from `start` to `end`, or `None` when no dictation older
    /// than `start` is left. Saved ones do not count as older: they stay when
    /// the rest is deleted.
    fn words_between(conn: &Connection, start: i64, end: i64) -> Result<Option<u32>> {
        let reaches_back: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM transcription_history
             WHERE timestamp < ?1 AND saved = 0 AND source_name IS NULL)",
            params![start],
            |row| row.get(0),
        )?;
        if !reaches_back {
            return Ok(None);
        }
        let mut stmt = conn.prepare(
            "SELECT COALESCE(post_processed_text, transcription_text)
             FROM transcription_history
             WHERE timestamp >= ?1 AND timestamp <= ?2
               AND source_name IS NULL AND transcription_text != ''",
        )?;
        let texts = stmt.query_map(params![start, end], |row| row.get::<_, String>(0))?;
        let mut words = 0u32;
        for text in texts {
            words = words.saturating_add(text?.split_whitespace().count() as u32);
        }
        Ok(Some(words))
    }

    /// All-time words and the day streak; `utc_offset_seconds` places day
    /// boundaries at local midnight.
    pub fn usage_totals(&self, now: i64, utc_offset_seconds: i64) -> Result<UsageTotals> {
        let conn = self.get_connection()?;
        Self::usage_totals_with_conn(&conn, now, utc_offset_seconds)
    }

    fn usage_totals_with_conn(
        conn: &Connection,
        now: i64,
        utc_offset_seconds: i64,
    ) -> Result<UsageTotals> {
        let mut stmt = conn.prepare(
            "SELECT timestamp, COALESCE(post_processed_text, transcription_text)
             FROM transcription_history
             WHERE source_name IS NULL AND transcription_text != ''",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut dictations = 0u32;
        let mut words = 0u32;
        let mut days = std::collections::BTreeSet::new();
        for row in rows {
            let (timestamp, text) = row?;
            dictations += 1;
            words = words.saturating_add(text.split_whitespace().count() as u32);
            days.insert((timestamp + utc_offset_seconds).div_euclid(DAY_SECONDS));
        }
        let today = (now + utc_offset_seconds).div_euclid(DAY_SECONDS);
        Ok(UsageTotals {
            dictations,
            words,
            streak_days: day_streak(&days, today),
        })
    }

    /// One page of history, newest first. `search` keeps entries whose title,
    /// transcript or processed text contains it (case-insensitive for ASCII).
    fn query_history_page(
        conn: &Connection,
        cursor: Option<i64>,
        limit: Option<usize>,
        search: Option<&str>,
        saved_only: bool,
    ) -> Result<PaginatedHistory> {
        let limit = limit.map(|l| l.min(100));
        let mut conditions: Vec<&str> = Vec::new();
        let mut values: Vec<rusqlite::types::Value> = Vec::new();

        if saved_only {
            conditions.push("saved = 1");
        }

        if let Some(cursor_id) = cursor {
            conditions.push("id < ?");
            values.push(cursor_id.into());
        }
        if let Some(term) = search.map(str::trim).filter(|term| !term.is_empty()) {
            let escaped = term
                .replace('\\', r"\\")
                .replace('%', r"\%")
                .replace('_', r"\_");
            conditions.push(
                r"(transcription_text LIKE ? ESCAPE '\'
                 OR COALESCE(post_processed_text, '') LIKE ? ESCAPE '\'
                 OR title LIKE ? ESCAPE '\'
                 OR COALESCE(app_name, '') LIKE ? ESCAPE '\')",
            );
            let pattern = format!("%{escaped}%");
            for _ in 0..4 {
                values.push(pattern.clone().into());
            }
        }

        let mut sql = String::from(
            "SELECT id, file_name, timestamp, saved, title, transcription_text, post_processed_text, post_process_prompt, post_process_requested, source_name, uncorrected_text, app_name
             FROM transcription_history",
        );
        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }
        sql.push_str(" ORDER BY id DESC");
        if let Some(lim) = limit {
            sql.push_str(" LIMIT ?");
            values.push(((lim + 1) as i64).into());
        }

        let mut stmt = conn.prepare(&sql)?;
        let mut entries = stmt
            .query_map(
                rusqlite::params_from_iter(values.iter()),
                Self::map_history_entry,
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let has_more = limit.is_some_and(|lim| entries.len() > lim);
        if has_more {
            entries.pop();
        }

        Ok(PaginatedHistory { entries, has_more })
    }

    #[cfg(test)]
    fn get_latest_entry_with_conn(conn: &Connection) -> Result<Option<HistoryEntry>> {
        let mut stmt = conn.prepare(
            "SELECT
                id,
                file_name,
                timestamp,
                saved,
                title,
                transcription_text,
                post_processed_text,
                post_process_prompt,
                post_process_requested,
                source_name,
                uncorrected_text,
                app_name
             FROM transcription_history
             ORDER BY timestamp DESC
             LIMIT 1",
        )?;

        let entry = stmt.query_row([], Self::map_history_entry).optional()?;
        Ok(entry)
    }

    /// Get the latest dictation with non-empty transcription text. Files are
    /// left out: a long file's transcript is never the "last transcript".
    pub fn get_latest_completed_entry(&self) -> Result<Option<HistoryEntry>> {
        let conn = self.get_connection()?;
        Self::get_latest_completed_entry_with_conn(&conn)
    }

    fn get_latest_completed_entry_with_conn(conn: &Connection) -> Result<Option<HistoryEntry>> {
        Ok(Self::recent_dictations_with_conn(conn, 1)?.pop())
    }

    /// The last `limit` dictations with text, newest first; files are left out.
    pub fn get_recent_dictations(&self, limit: usize) -> Result<Vec<HistoryEntry>> {
        Self::recent_dictations_with_conn(&self.get_connection()?, limit)
    }

    fn recent_dictations_with_conn(conn: &Connection, limit: usize) -> Result<Vec<HistoryEntry>> {
        let mut stmt = conn.prepare(
            "SELECT
                id,
                file_name,
                timestamp,
                saved,
                title,
                transcription_text,
                post_processed_text,
                post_process_prompt,
                post_process_requested,
                source_name,
                uncorrected_text,
                app_name
             FROM transcription_history
             WHERE transcription_text != '' AND source_name IS NULL
             ORDER BY timestamp DESC, id DESC
             LIMIT ?1",
        )?;

        let entries = stmt
            .query_map([limit as i64], Self::map_history_entry)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(entries)
    }

    pub async fn toggle_saved_status(&self, id: i64) -> Result<()> {
        let conn = self.get_connection()?;

        // Get current saved status
        let current_saved: bool = conn.query_row(
            "SELECT saved FROM transcription_history WHERE id = ?1",
            params![id],
            |row| row.get("saved"),
        )?;

        let new_saved = !current_saved;

        conn.execute(
            "UPDATE transcription_history SET saved = ?1 WHERE id = ?2",
            params![new_saved, id],
        )?;

        debug!("Toggled saved status for entry {}: {}", id, new_saved);

        // Emit history updated event
        if let Err(e) = (HistoryUpdatePayload::Toggled { id }).emit(&self.app_handle) {
            error!("Failed to emit history-updated event: {}", e);
        }

        Ok(())
    }

    pub fn get_audio_file_path(&self, file_name: &str) -> PathBuf {
        self.recordings_dir.join(file_name)
    }

    pub async fn get_entry_by_id(&self, id: i64) -> Result<Option<HistoryEntry>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare(
            "SELECT
                id,
                file_name,
                timestamp,
                saved,
                title,
                transcription_text,
                post_processed_text,
                post_process_prompt,
                post_process_requested,
                source_name,
                uncorrected_text,
                app_name
             FROM transcription_history
             WHERE id = ?1",
        )?;

        let entry = stmt.query_row([id], Self::map_history_entry).optional()?;

        Ok(entry)
    }

    pub async fn delete_entry(&self, id: i64) -> Result<()> {
        let conn = self.get_connection()?;

        // Get the entry to find the file name
        if let Some(entry) = self.get_entry_by_id(id).await? {
            // Delete the audio file first
            let file_path = self.get_audio_file_path(&entry.file_name);
            if file_path.exists() {
                if let Err(e) = fs::remove_file(&file_path) {
                    error!("Failed to delete audio file {}: {}", entry.file_name, e);
                    // Continue with database deletion even if file deletion fails
                }
            }
        }

        // Delete from database
        conn.execute(
            "DELETE FROM transcription_history WHERE id = ?1",
            params![id],
        )?;

        debug!("Deleted history entry with id: {}", id);

        // Emit history updated event
        if let Err(e) = (HistoryUpdatePayload::Deleted { id }).emit(&self.app_handle) {
            error!("Failed to emit history-updated event: {}", e);
        }
        crate::tray::update_tray_menu(&self.app_handle);

        Ok(())
    }

    /// Deletes these entries and their recordings in one go (History's
    /// "Delete shown"). Returns how many rows were deleted.
    pub fn delete_entries(&self, entries: &[HistoryEntry]) -> Result<u32> {
        for entry in entries {
            let file_path = self.get_audio_file_path(&entry.file_name);
            if file_path.exists() {
                if let Err(e) = fs::remove_file(&file_path) {
                    error!("Failed to delete audio file {}: {}", entry.file_name, e);
                }
            }
        }
        let ids: Vec<i64> = entries.iter().map(|entry| entry.id).collect();
        let mut conn = self.get_connection()?;
        let deleted = Self::delete_ids_with_conn(&mut conn, &ids)?;
        debug!("Deleted {} history entries", deleted);
        for id in ids {
            if let Err(e) = (HistoryUpdatePayload::Deleted { id }).emit(&self.app_handle) {
                error!("Failed to emit history-updated event: {}", e);
            }
        }
        crate::tray::update_tray_menu(&self.app_handle);
        Ok(deleted)
    }

    fn delete_ids_with_conn(conn: &mut Connection, ids: &[i64]) -> Result<u32> {
        let transaction = conn.transaction()?;
        let mut deleted = 0u32;
        {
            let mut stmt =
                transaction.prepare("DELETE FROM transcription_history WHERE id = ?1")?;
            for id in ids {
                deleted += stmt.execute(params![id])? as u32;
            }
        }
        transaction.commit()?;
        Ok(deleted)
    }

    fn format_timestamp_title(&self, timestamp: i64) -> String {
        if let Some(utc_datetime) = DateTime::from_timestamp(timestamp, 0) {
            // Convert UTC to local timezone
            let local_datetime = utc_datetime.with_timezone(&Local);
            local_datetime.format("%B %e, %Y - %l:%M%p").to_string()
        } else {
            format!("Recording {}", timestamp)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{params, Connection};

    fn setup_conn() -> Connection {
        let conn = Connection::open_in_memory().expect("open in-memory db");
        conn.execute_batch(
            "CREATE TABLE transcription_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                file_name TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                saved BOOLEAN NOT NULL DEFAULT 0,
                title TEXT NOT NULL,
                transcription_text TEXT NOT NULL,
                post_processed_text TEXT,
                post_process_prompt TEXT,
                post_process_requested BOOLEAN NOT NULL DEFAULT 0,
                source_name TEXT,
                uncorrected_text TEXT,
                app_name TEXT
            );",
        )
        .expect("create transcription_history table");
        conn
    }

    #[test]
    fn history_exports_as_markdown_with_local_times() {
        let entry = |id: i64, timestamp: i64, text: &str| HistoryEntry {
            id,
            file_name: format!("handy-{timestamp}.wav"),
            timestamp,
            saved: false,
            title: String::new(),
            transcription_text: text.to_string(),
            post_processed_text: None,
            post_process_prompt: None,
            post_process_requested: false,
            source_name: None,
            uncorrected_text: None,
            app_name: None,
        };
        // 2026-03-09 15:05 UTC, shown at UTC+5:30.
        let at = 1_773_068_700;
        let mut saved = entry(3, at, "raw words");
        saved.post_processed_text = Some("Cleaned words.".to_string());
        saved.saved = true;
        saved.app_name = Some("Slack".to_string());
        let mut file = entry(2, at - 60 * 60, "From a file.");
        file.source_name = Some("talk.mp3".to_string());
        let empty = entry(1, at - 2 * 60 * 60, "  ");
        let (markdown, count) = history_markdown(&[saved, file, empty], 5 * 60 * 60 + 30 * 60);
        assert_eq!(count, 2);
        assert_eq!(
            markdown,
            "# Voice Workspace history\n\
             \n## March 9, 2026, 8:35 PM · in Slack · saved\n\nCleaned words.\n\
             \n## March 9, 2026, 7:35 PM · talk.mp3\n\nFrom a file.\n"
        );
        assert_eq!(
            history_markdown(&[], 0),
            ("# Voice Workspace history\n".to_string(), 0)
        );
    }

    #[test]
    fn matching_entries_follow_the_search_and_saved_filter() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "first note about lunch", None);
        insert_entry(&conn, 200, "second about dinner", None);
        insert_entry(&conn, 300, "third about lunch", None);
        conn.execute(
            "UPDATE transcription_history SET saved = 1 WHERE timestamp = 100",
            [],
        )
        .expect("save");
        let texts = |search: Option<&str>, saved_only: bool| -> Vec<String> {
            HistoryManager::query_history_page(&conn, None, None, search, saved_only)
                .expect("page")
                .entries
                .into_iter()
                .map(|entry| entry.transcription_text)
                .collect()
        };
        assert_eq!(
            texts(Some("lunch"), false),
            ["third about lunch", "first note about lunch"]
        );
        assert_eq!(texts(Some("lunch"), true), ["first note about lunch"]);
        assert_eq!(texts(None, false).len(), 3);
    }

    #[test]
    fn search_finds_entries_by_the_app_they_went_into() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "see you at noon", None);
        insert_entry(&conn, 200, "the quarterly numbers", None);
        conn.execute(
            "UPDATE transcription_history SET app_name = 'Slack' WHERE timestamp = 100",
            [],
        )
        .expect("set app");
        let found = HistoryManager::query_history_page(&conn, None, None, Some("slack"), false)
            .expect("search")
            .entries;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].app_name.as_deref(), Some("Slack"));
        assert_eq!(found[0].transcription_text, "see you at noon");
    }

    #[test]
    fn deleting_the_matching_entries_keeps_the_rest() {
        let mut conn = setup_conn();
        insert_entry(&conn, 100, "lunch at noon", None);
        insert_entry(&conn, 200, "dinner at eight", None);
        insert_entry(&conn, 300, "lunch on Friday", None);
        let matching: Vec<i64> =
            HistoryManager::query_history_page(&conn, None, None, Some("lunch"), false)
                .expect("page")
                .entries
                .iter()
                .map(|entry| entry.id)
                .collect();
        let deleted = HistoryManager::delete_ids_with_conn(&mut conn, &matching).expect("delete");
        assert_eq!(deleted, 2);
        let left = HistoryManager::query_history_page(&conn, None, None, None, false)
            .expect("rest")
            .entries;
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].transcription_text, "dinner at eight");
        // Deleting ids that are already gone deletes nothing.
        assert_eq!(
            HistoryManager::delete_ids_with_conn(&mut conn, &matching).expect("again"),
            0
        );
    }

    fn insert_entry(conn: &Connection, timestamp: i64, text: &str, post_processed: Option<&str>) {
        conn.execute(
            "INSERT INTO transcription_history (
                file_name,
                timestamp,
                saved,
                title,
                transcription_text,
                post_processed_text,
                post_process_prompt,
                post_process_requested
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                format!("handy-{}.wav", timestamp),
                timestamp,
                false,
                format!("Recording {}", timestamp),
                text,
                post_processed,
                Option::<String>::None,
                false,
            ],
        )
        .expect("insert history entry");
    }

    #[test]
    fn history_search_filters_and_pages() {
        let conn = setup_conn();
        insert_entry(&conn, 1, "deploy to kubernetes", None);
        insert_entry(&conn, 2, "lunch at noon", None);
        insert_entry(&conn, 3, "cuba ernets cluster", Some("Kubernetes cluster"));
        insert_entry(&conn, 4, "100% done_now", None);

        let page =
            HistoryManager::query_history_page(&conn, None, Some(1), Some(" KUBERNETES "), false)
                .expect("search page");
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.entries[0].timestamp, 3);
        assert!(page.has_more);

        let next = HistoryManager::query_history_page(
            &conn,
            Some(page.entries[0].id),
            Some(1),
            Some("kubernetes"),
            false,
        )
        .expect("next page");
        assert_eq!(next.entries.len(), 1);
        assert_eq!(next.entries[0].timestamp, 1);
        assert!(!next.has_more);

        // LIKE wildcards in the search are matched literally.
        let literal =
            HistoryManager::query_history_page(&conn, None, Some(10), Some("0% d"), false)
                .expect("literal search");
        assert_eq!(literal.entries.len(), 1);
        let underscore =
            HistoryManager::query_history_page(&conn, None, Some(10), Some("e_n"), false)
                .expect("underscore search");
        assert_eq!(underscore.entries.len(), 1);
        assert_eq!(underscore.entries[0].timestamp, 4);

        let everything =
            HistoryManager::query_history_page(&conn, None, Some(10), Some("   "), false)
                .expect("all");
        assert_eq!(everything.entries.len(), 4);

        conn.execute(
            "UPDATE transcription_history SET saved = 1 WHERE timestamp IN (2, 3)",
            [],
        )
        .expect("save two");
        let saved = HistoryManager::query_history_page(&conn, None, Some(10), None, true)
            .expect("saved only");
        let stamps: Vec<i64> = saved.entries.iter().map(|e| e.timestamp).collect();
        assert_eq!(stamps, vec![3, 2]);
        let saved_search =
            HistoryManager::query_history_page(&conn, None, Some(10), Some("kubernetes"), true)
                .expect("saved search");
        assert_eq!(saved_search.entries.len(), 1);
        assert_eq!(saved_search.entries[0].timestamp, 3);
    }

    #[test]
    fn editing_text_keeps_what_the_app_first_wrote() {
        let conn = setup_conn();
        insert_entry(&conn, 1, "deploy to cuba ernets", None);
        insert_entry(
            &conn,
            2,
            "cuba ernets cluster",
            Some("Cuba Ernets cluster."),
        );
        insert_entry(&conn, 3, "", None);

        let edited = HistoryManager::edit_entry_text_with_conn(&conn, 1, " deploy to Kubernetes ")
            .expect("edit dictation");
        assert_eq!(edited.transcription_text, "deploy to Kubernetes");
        assert_eq!(
            edited.uncorrected_text.as_deref(),
            Some("deploy to cuba ernets")
        );

        // A second edit keeps the first original.
        let again = HistoryManager::edit_entry_text_with_conn(&conn, 1, "Deploy to Kubernetes.")
            .expect("edit again");
        assert_eq!(again.transcription_text, "Deploy to Kubernetes.");
        assert_eq!(
            again.uncorrected_text.as_deref(),
            Some("deploy to cuba ernets")
        );

        // With AI cleanup, the delivered (processed) text is edited.
        let processed = HistoryManager::edit_entry_text_with_conn(&conn, 2, "Kubernetes cluster.")
            .expect("edit processed");
        assert_eq!(processed.transcription_text, "cuba ernets cluster");
        assert_eq!(
            processed.post_processed_text.as_deref(),
            Some("Kubernetes cluster.")
        );
        assert_eq!(
            processed.uncorrected_text.as_deref(),
            Some("Cuba Ernets cluster.")
        );

        // Saving the same text changes nothing.
        let same = HistoryManager::edit_entry_text_with_conn(&conn, 2, "Kubernetes cluster.")
            .expect("same text");
        assert_eq!(
            same.uncorrected_text.as_deref(),
            Some("Cuba Ernets cluster.")
        );

        assert!(HistoryManager::edit_entry_text_with_conn(&conn, 1, "   ").is_err());
        assert!(HistoryManager::edit_entry_text_with_conn(&conn, 3, "text").is_err());
        assert!(HistoryManager::edit_entry_text_with_conn(&conn, 99, "text").is_err());
    }

    #[test]
    fn usage_counts_this_weeks_dictations_by_local_day() {
        let conn = setup_conn();
        let day = DAY_SECONDS;
        // UTC+5:30, so local midnight is 18:30 UTC the day before.
        let offset = 5 * 60 * 60 + 30 * 60;
        let now = 200 * day + 12 * 60 * 60; // local 17:30 on day 200
        let local = |d: i64, hour: i64| d * day + hour * 60 * 60 - offset;
        insert_entry(&conn, local(193, 23), "eight days ago", None);
        insert_entry(&conn, local(194, 0), "six days ago here", None);
        insert_entry(&conn, local(198, 9), "two words", None);
        insert_entry(
            &conn,
            local(200, 8),
            "raw text",
            Some("Cleaned up text here."),
        );
        insert_entry(&conn, local(200, 9), "", None);
        insert_entry(&conn, local(200, 10), "a long file transcript", None);
        conn.execute(
            "UPDATE transcription_history SET source_name = 'talk.mp3' WHERE transcription_text = 'a long file transcript'",
            [],
        )
        .expect("mark file");

        let no_audio = |_: &str| None;
        let stats =
            HistoryManager::usage_week_with_conn(&conn, now, offset, no_audio).expect("stats");
        assert_eq!(
            stats,
            UsageStats {
                dictations: 3,
                words: 10,
                previous_words: None,
                daily_words: vec![4, 0, 0, 0, 2, 0, 4],
                words_per_minute: None,
                top_apps: vec![],
            }
        );

        // Speed comes from the recordings still kept; two seconds of audio is
        // too little to judge from.
        let short = |name: &str| (name == format!("handy-{}.wav", local(198, 9))).then_some(2.0);
        let stats = HistoryManager::usage_week_with_conn(&conn, now, offset, short).expect("short");
        assert_eq!(stats.words_per_minute, None);
        // 8 words over 60 seconds, one recording missing.
        let kept = |name: &str| {
            [local(194, 0), local(200, 8)]
                .iter()
                .any(|t| name == format!("handy-{t}.wav"))
                .then_some(30.0)
        };
        let stats = HistoryManager::usage_week_with_conn(&conn, now, offset, kept).expect("kept");
        assert_eq!(stats.words_per_minute, Some(8));

        let empty = HistoryManager::usage_week_with_conn(&conn, now + 30 * day, offset, no_audio)
            .expect("none");
        assert_eq!(empty.dictations, 0);
        assert_eq!(empty.daily_words, vec![0; 7]);
    }

    #[test]
    fn usage_compares_with_the_week_before_only_when_history_reaches_it() {
        let conn = setup_conn();
        let now = 200 * DAY_SECONDS + 12 * 60 * 60;
        let at = |day: i64, hour: i64| day * DAY_SECONDS + hour * 60 * 60;
        insert_entry(&conn, at(200, 9), "this week", None);
        insert_entry(&conn, at(187, 0), "first day before", None);
        insert_entry(&conn, at(193, 12), "same hour", None);
        // Later than now on the last day of that week: this week has not got
        // there yet.
        insert_entry(&conn, at(193, 13), "one hour later than now", None);
        let previous = || {
            HistoryManager::usage_week_with_conn(&conn, now, 0, |_| None)
                .expect("stats")
                .previous_words
        };
        assert_eq!(previous(), None);

        insert_entry(&conn, at(150, 9), "kept", None);
        conn.execute(
            "UPDATE transcription_history SET saved = 1 WHERE transcription_text = 'kept'",
            [],
        )
        .expect("save it");
        assert_eq!(previous(), None);

        insert_entry(&conn, at(186, 23), "older", None);
        assert_eq!(previous(), Some(5));
    }

    #[test]
    fn usage_lists_the_programs_dictated_into_most() {
        let conn = setup_conn();
        let now = 200 * DAY_SECONDS;
        let entries = [
            ("one two three", Some("Slack")),
            ("four five", Some("slack")),
            ("a b c d", Some("WINWORD")),
            ("x y", Some("chrome")),
            ("z", Some("Notepad")),
            ("no program here at all", None),
            ("blank name", Some("  ")),
        ];
        for (i, (text, app)) in entries.iter().enumerate() {
            let timestamp = now - 100 + i as i64;
            insert_entry(&conn, timestamp, text, None);
            conn.execute(
                "UPDATE transcription_history SET app_name = ?1 WHERE timestamp = ?2",
                params![app, timestamp],
            )
            .expect("set app");
        }
        // An old dictation does not count toward this week.
        insert_entry(&conn, now - 30 * DAY_SECONDS, "old words in notepad", None);
        conn.execute(
            "UPDATE transcription_history SET app_name = 'Notepad' WHERE timestamp = ?1",
            params![now - 30 * DAY_SECONDS],
        )
        .expect("set old app");

        let stats = HistoryManager::usage_week_with_conn(&conn, now, 0, |_| None).expect("stats");
        assert_eq!(
            stats.top_apps,
            vec![
                AppWords {
                    name: "Slack".to_string(),
                    words: 5,
                },
                AppWords {
                    name: "WINWORD".to_string(),
                    words: 4,
                },
                AppWords {
                    name: "chrome".to_string(),
                    words: 2,
                },
            ]
        );
    }

    #[test]
    fn usage_totals_count_all_words_and_the_day_streak() {
        let conn = setup_conn();
        let day = DAY_SECONDS;
        // UTC-6: local midnight is 06:00 UTC.
        let offset = -6 * 60 * 60;
        let today_noon = 100 * day + 18 * 60 * 60;
        insert_entry(&conn, today_noon, "one two", None);
        insert_entry(&conn, today_noon - day, "three", None);
        // 01:00 UTC on day 99 is still the evening of local day 98.
        insert_entry(&conn, 99 * day + 60 * 60, "four five six", None);
        insert_entry(&conn, today_noon - 5 * day, "seven", None);
        let totals =
            HistoryManager::usage_totals_with_conn(&conn, today_noon + 60, offset).expect("totals");
        assert_eq!(
            totals,
            UsageTotals {
                dictations: 4,
                words: 7,
                streak_days: 3
            }
        );
        // Tomorrow, with nothing dictated yet, the streak still stands.
        let tomorrow =
            HistoryManager::usage_totals_with_conn(&conn, today_noon + day, offset).expect("next");
        assert_eq!(tomorrow.streak_days, 3);
        // The day after, it has ended.
        let later = HistoryManager::usage_totals_with_conn(&conn, today_noon + 2 * day, offset)
            .expect("later");
        assert_eq!(later.streak_days, 0);
    }

    fn user_version(conn: &Connection) -> i32 {
        conn.pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("read user_version")
    }

    #[test]
    fn migrating_adds_source_name_without_raising_the_version() {
        let mut conn = Connection::open_in_memory().expect("open in-memory db");
        HistoryManager::apply_migrations(&mut conn).expect("migrate");
        assert!(HistoryManager::has_column(&conn, "source_name").expect("read table info"));
        assert!(HistoryManager::has_column(&conn, "uncorrected_text").expect("read table info"));
        assert!(HistoryManager::has_column(&conn, "app_name").expect("read table info"));
        assert_eq!(user_version(&conn), MIGRATIONS.len() as i32);

        // Opening it again changes nothing.
        HistoryManager::apply_migrations(&mut conn).expect("migrate again");
        assert_eq!(user_version(&conn), MIGRATIONS.len() as i32);
    }

    #[test]
    fn a_database_from_a_newer_handy_still_opens() {
        let mut conn = Connection::open_in_memory().expect("open in-memory db");
        HistoryManager::apply_migrations(&mut conn).expect("migrate");
        conn.execute(
            "ALTER TABLE transcription_history ADD COLUMN from_the_future TEXT",
            [],
        )
        .expect("add newer column");
        conn.pragma_update(None, "user_version", MIGRATIONS.len() as i32 + 3)
            .expect("set newer version");

        HistoryManager::apply_migrations(&mut conn).expect("open newer database");
        insert_entry(&conn, 100, "still works", None);
        let entry = HistoryManager::get_latest_entry_with_conn(&conn)
            .expect("fetch latest entry")
            .expect("entry exists");
        assert_eq!(entry.transcription_text, "still works");
    }

    #[test]
    fn get_latest_entry_returns_none_when_empty() {
        let conn = setup_conn();
        let entry = HistoryManager::get_latest_entry_with_conn(&conn).expect("fetch latest entry");
        assert!(entry.is_none());
    }

    #[test]
    fn get_latest_entry_returns_newest_entry() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "first", None);
        insert_entry(&conn, 200, "second", Some("processed"));

        let entry = HistoryManager::get_latest_entry_with_conn(&conn)
            .expect("fetch latest entry")
            .expect("entry exists");

        assert_eq!(entry.timestamp, 200);
        assert_eq!(entry.transcription_text, "second");
        assert_eq!(entry.post_processed_text.as_deref(), Some("processed"));
    }

    #[test]
    fn get_latest_completed_entry_skips_empty_entries() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "completed", None);
        insert_entry(&conn, 200, "", None);

        let entry = HistoryManager::get_latest_completed_entry_with_conn(&conn)
            .expect("fetch latest completed entry")
            .expect("completed entry exists");

        assert_eq!(entry.timestamp, 100);
        assert_eq!(entry.transcription_text, "completed");
    }

    #[test]
    fn recent_dictations_come_newest_first() {
        let conn = setup_conn();
        for (timestamp, text) in [(100, "one"), (300, "three"), (200, "two"), (400, "")] {
            insert_entry(&conn, timestamp, text, None);
        }
        let texts: Vec<String> = HistoryManager::recent_dictations_with_conn(&conn, 2)
            .expect("fetch recent dictations")
            .into_iter()
            .map(|entry| entry.transcription_text)
            .collect();
        assert_eq!(texts, ["three", "two"]);
    }

    #[test]
    fn get_latest_completed_entry_skips_files() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "dictated", None);
        conn.execute(
            "INSERT INTO transcription_history (file_name, timestamp, saved, title, transcription_text, source_name)
             VALUES ('handy-file-1.wav', 200, 1, 'file', 'from a file', 'talk.mp3')",
            [],
        )
        .expect("insert file entry");

        let entry = HistoryManager::get_latest_completed_entry_with_conn(&conn)
            .expect("fetch latest completed entry")
            .expect("completed entry exists");

        assert_eq!(entry.transcription_text, "dictated");
    }
}
