use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use hyperlock_core::{ActivePass, RuleQuotaState};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::ConfigError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleType {
    Domain,
    App,
}

impl RuleType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Domain => "domain",
            Self::App => "app",
        }
    }
}

impl FromStr for RuleType {
    type Err = ConfigError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "domain" => Ok(Self::Domain),
            "app" => Ok(Self::App),
            other => Err(ConfigError::InvalidData(format!(
                "unknown rule_type: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    Blacklist,
    Allowlist,
}

impl ListMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blacklist => "blacklist",
            Self::Allowlist => "allowlist",
        }
    }
}

impl FromStr for ListMode {
    type Err = ConfigError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "blacklist" => Ok(Self::Blacklist),
            "allowlist" => Ok(Self::Allowlist),
            other => Err(ConfigError::InvalidData(format!(
                "unknown list_mode: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    pub id: String,
    pub task_intent: String,
    pub lock_level: u8,
    pub planned_mins: i64,
    pub focus_mins: i64,
    pub flow_mins: i64,
    pub started_at: String,
    pub ended_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBlockRule {
    pub rule_type: RuleType,
    pub pattern: String,
    pub list_mode: ListMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRuleRecord {
    pub id: i64,
    pub rule_type: RuleType,
    pub pattern: String,
    pub list_mode: ListMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFrictionLog {
    pub session_id: String,
    pub target: String,
    pub reason: Option<String>,
    pub bypassed: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrictionLogRecord {
    pub id: i64,
    pub session_id: String,
    pub target: String,
    pub reason: Option<String>,
    pub bypassed: bool,
    pub created_at: String,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open_default() -> Result<Self, ConfigError> {
        let path = default_db_path()?;
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self, ConfigError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, ConfigError> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), ConfigError> {
        self.conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                task_intent TEXT NOT NULL,
                lock_level INTEGER NOT NULL CHECK (lock_level IN (1, 2, 3)),
                planned_mins INTEGER NOT NULL,
                focus_mins INTEGER NOT NULL DEFAULT 0,
                flow_mins INTEGER NOT NULL DEFAULT 0,
                started_at TEXT NOT NULL,
                ended_at TEXT
            );

            CREATE TABLE IF NOT EXISTS block_rules (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                rule_type TEXT NOT NULL CHECK (rule_type IN ('domain', 'app')),
                pattern TEXT NOT NULL UNIQUE,
                list_mode TEXT NOT NULL CHECK (list_mode IN ('blacklist', 'allowlist'))
            );

            CREATE TABLE IF NOT EXISTS friction_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id TEXT NOT NULL,
                target TEXT NOT NULL,
                reason TEXT,
                bypassed INTEGER NOT NULL CHECK (bypassed IN (0, 1)),
                created_at TEXT NOT NULL,
                FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS rule_quota_state (
                rule_id TEXT PRIMARY KEY,
                cycle_start_utc INTEGER NOT NULL,
                completed_focus_cycles INTEGER NOT NULL,
                consumed_secs INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS active_passes (
                rule_id TEXT PRIMARY KEY,
                started_at_utc INTEGER NOT NULL,
                expires_at_utc INTEGER NOT NULL
            );
            "#,
        )?;
        Ok(())
    }

    pub fn create_session(&self, session: &SessionRecord) -> Result<(), ConfigError> {
        if !(1..=3).contains(&session.lock_level) {
            return Err(ConfigError::InvalidData(format!(
                "lock_level must be 1, 2, or 3 (got {})",
                session.lock_level
            )));
        }
        self.conn.execute(
            r#"
            INSERT INTO sessions (
                id, task_intent, lock_level, planned_mins, focus_mins, flow_mins, started_at, ended_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
            params![
                session.id,
                session.task_intent,
                i64::from(session.lock_level),
                session.planned_mins,
                session.focus_mins,
                session.flow_mins,
                session.started_at,
                session.ended_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_session(&self, id: &str) -> Result<Option<SessionRecord>, ConfigError> {
        let row = self
            .conn
            .query_row(
                r#"
                SELECT id, task_intent, lock_level, planned_mins, focus_mins, flow_mins, started_at, ended_at
                FROM sessions
                WHERE id = ?1
                "#,
                params![id],
                |row| {
                    let lock_level_raw: i64 = row.get(2)?;
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        lock_level_raw,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, Option<String>>(7)?,
                    ))
                },
            )
            .optional()?;

        match row {
            None => Ok(None),
            Some((
                id,
                task_intent,
                lock_level_raw,
                planned_mins,
                focus_mins,
                flow_mins,
                started_at,
                ended_at,
            )) => {
                let lock_level = u8::try_from(lock_level_raw).map_err(|_| {
                    ConfigError::InvalidData(format!("invalid lock_level: {lock_level_raw}"))
                })?;
                Ok(Some(SessionRecord {
                    id,
                    task_intent,
                    lock_level,
                    planned_mins,
                    focus_mins,
                    flow_mins,
                    started_at,
                    ended_at,
                }))
            }
        }
    }

    pub fn update_session_progress(
        &self,
        id: &str,
        focus_mins: i64,
        flow_mins: i64,
    ) -> Result<bool, ConfigError> {
        let updated = self.conn.execute(
            r#"
            UPDATE sessions
            SET focus_mins = ?1, flow_mins = ?2
            WHERE id = ?3
            "#,
            params![focus_mins, flow_mins, id],
        )?;
        Ok(updated > 0)
    }

    pub fn end_session(
        &self,
        id: &str,
        focus_mins: i64,
        flow_mins: i64,
        ended_at: &str,
    ) -> Result<bool, ConfigError> {
        let updated = self.conn.execute(
            r#"
            UPDATE sessions
            SET focus_mins = ?1, flow_mins = ?2, ended_at = ?3
            WHERE id = ?4
            "#,
            params![focus_mins, flow_mins, ended_at, id],
        )?;
        Ok(updated > 0)
    }

    pub fn list_sessions(&self, limit: usize) -> Result<Vec<SessionRecord>, ConfigError> {
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, task_intent, lock_level, planned_mins, focus_mins, flow_mins, started_at, ended_at
            FROM sessions
            ORDER BY started_at DESC
            LIMIT ?1
            "#,
        )?;
        let rows = stmt.query_map(params![limit_i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, Option<String>>(7)?,
            ))
        })?;

        let mut sessions = Vec::new();
        for item in rows {
            let (
                id,
                task_intent,
                lock_level_raw,
                planned_mins,
                focus_mins,
                flow_mins,
                started_at,
                ended_at,
            ) = item?;
            let lock_level = u8::try_from(lock_level_raw).map_err(|_| {
                ConfigError::InvalidData(format!("invalid lock_level: {lock_level_raw}"))
            })?;
            sessions.push(SessionRecord {
                id,
                task_intent,
                lock_level,
                planned_mins,
                focus_mins,
                flow_mins,
                started_at,
                ended_at,
            });
        }
        Ok(sessions)
    }

    pub fn delete_session(&self, id: &str) -> Result<bool, ConfigError> {
        let deleted = self
            .conn
            .execute("DELETE FROM sessions WHERE id = ?1", params![id])?;
        Ok(deleted > 0)
    }

    pub fn add_block_rule(&self, rule: &NewBlockRule) -> Result<BlockRuleRecord, ConfigError> {
        let normalized_pattern = rule.pattern.trim().to_lowercase();
        if normalized_pattern.is_empty() {
            return Err(ConfigError::InvalidData(
                "block rule pattern cannot be empty".to_string(),
            ));
        }

        self.conn.execute(
            r#"
            INSERT INTO block_rules (rule_type, pattern, list_mode)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(pattern) DO UPDATE SET
                rule_type = excluded.rule_type,
                list_mode = excluded.list_mode
            "#,
            params![
                rule.rule_type.as_str(),
                normalized_pattern,
                rule.list_mode.as_str(),
            ],
        )?;

        self.get_block_rule_by_pattern(&normalized_pattern)?
            .ok_or_else(|| {
                ConfigError::InvalidData("failed to read inserted block rule".to_string())
            })
    }

    pub fn get_block_rule_by_pattern(
        &self,
        pattern: &str,
    ) -> Result<Option<BlockRuleRecord>, ConfigError> {
        let normalized = pattern.trim().to_lowercase();
        let row = self
            .conn
            .query_row(
                r#"
                SELECT id, rule_type, pattern, list_mode
                FROM block_rules
                WHERE pattern = ?1
                "#,
                params![normalized],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;

        match row {
            None => Ok(None),
            Some((id, rule_type_raw, pattern, list_mode_raw)) => Ok(Some(BlockRuleRecord {
                id,
                rule_type: RuleType::from_str(&rule_type_raw)?,
                pattern,
                list_mode: ListMode::from_str(&list_mode_raw)?,
            })),
        }
    }

    pub fn list_block_rules(&self) -> Result<Vec<BlockRuleRecord>, ConfigError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, rule_type, pattern, list_mode
            FROM block_rules
            ORDER BY id ASC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;

        let mut rules = Vec::new();
        for item in rows {
            let (id, rule_type_raw, pattern, list_mode_raw) = item?;
            rules.push(BlockRuleRecord {
                id,
                rule_type: RuleType::from_str(&rule_type_raw)?,
                pattern,
                list_mode: ListMode::from_str(&list_mode_raw)?,
            });
        }
        Ok(rules)
    }

    pub fn list_block_rules_by_mode(
        &self,
        list_mode: ListMode,
    ) -> Result<Vec<BlockRuleRecord>, ConfigError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, rule_type, pattern, list_mode
            FROM block_rules
            WHERE list_mode = ?1
            ORDER BY id ASC
            "#,
        )?;
        let rows = stmt.query_map(params![list_mode.as_str()], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;

        let mut rules = Vec::new();
        for item in rows {
            let (id, rule_type_raw, pattern, list_mode_raw) = item?;
            rules.push(BlockRuleRecord {
                id,
                rule_type: RuleType::from_str(&rule_type_raw)?,
                pattern,
                list_mode: ListMode::from_str(&list_mode_raw)?,
            });
        }
        Ok(rules)
    }

    pub fn delete_block_rule(&self, id: i64) -> Result<bool, ConfigError> {
        let deleted = self
            .conn
            .execute("DELETE FROM block_rules WHERE id = ?1", params![id])?;
        Ok(deleted > 0)
    }

    pub fn delete_block_rule_by_pattern(&self, pattern: &str) -> Result<bool, ConfigError> {
        let normalized = pattern.trim().to_lowercase();
        let deleted = self.conn.execute(
            "DELETE FROM block_rules WHERE pattern = ?1",
            params![normalized],
        )?;
        Ok(deleted > 0)
    }

    pub fn insert_friction_log(
        &self,
        log: &NewFrictionLog,
    ) -> Result<FrictionLogRecord, ConfigError> {
        self.conn.execute(
            r#"
            INSERT INTO friction_logs (session_id, target, reason, bypassed, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
            params![
                log.session_id,
                log.target,
                log.reason,
                i64::from(u8::from(log.bypassed)),
                log.created_at,
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(FrictionLogRecord {
            id,
            session_id: log.session_id.clone(),
            target: log.target.clone(),
            reason: log.reason.clone(),
            bypassed: log.bypassed,
            created_at: log.created_at.clone(),
        })
    }

    pub fn list_friction_logs_for_session(
        &self,
        session_id: &str,
    ) -> Result<Vec<FrictionLogRecord>, ConfigError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, session_id, target, reason, bypassed, created_at
            FROM friction_logs
            WHERE session_id = ?1
            ORDER BY id ASC
            "#,
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
            ))
        })?;

        let mut logs = Vec::new();
        for item in rows {
            let (id, session_id, target, reason, bypassed_raw, created_at) = item?;
            logs.push(FrictionLogRecord {
                id,
                session_id,
                target,
                reason,
                bypassed: bypassed_raw != 0,
                created_at,
            });
        }
        Ok(logs)
    }

    pub fn load_quota_states(&self) -> Result<HashMap<String, RuleQuotaState>, ConfigError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT rule_id, cycle_start_utc, completed_focus_cycles, consumed_secs
            FROM rule_quota_state
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;

        let mut map = HashMap::new();
        for item in rows {
            let (rule_id, cycle_start_utc, cycles_raw, consumed_raw) = item?;
            let completed_focus_cycles = u32::try_from(cycles_raw.max(0)).unwrap_or(u32::MAX);
            let consumed_secs = u32::try_from(consumed_raw.max(0)).unwrap_or(u32::MAX);
            map.insert(
                rule_id.clone(),
                RuleQuotaState {
                    rule_id,
                    cycle_start_utc,
                    completed_focus_cycles,
                    consumed_secs,
                },
            );
        }
        Ok(map)
    }

    pub fn upsert_quota_state(&self, state: &RuleQuotaState) -> Result<(), ConfigError> {
        self.conn.execute(
            r#"
            INSERT INTO rule_quota_state (
                rule_id, cycle_start_utc, completed_focus_cycles, consumed_secs
            )
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(rule_id) DO UPDATE SET
                cycle_start_utc = excluded.cycle_start_utc,
                completed_focus_cycles = excluded.completed_focus_cycles,
                consumed_secs = excluded.consumed_secs
            "#,
            params![
                state.rule_id,
                state.cycle_start_utc,
                i64::from(state.completed_focus_cycles),
                i64::from(state.consumed_secs),
            ],
        )?;
        Ok(())
    }

    pub fn delete_quota_state(&self, rule_id: &str) -> Result<(), ConfigError> {
        self.conn.execute(
            "DELETE FROM rule_quota_state WHERE rule_id = ?1",
            params![rule_id],
        )?;
        Ok(())
    }

    pub fn load_active_passes(&self) -> Result<Vec<ActivePass>, ConfigError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT rule_id, started_at_utc, expires_at_utc
            FROM active_passes
            ORDER BY expires_at_utc ASC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ActivePass {
                rule_id: row.get(0)?,
                started_at_utc: row.get(1)?,
                expires_at_utc: row.get(2)?,
            })
        })?;

        let mut passes = Vec::new();
        for item in rows {
            passes.push(item?);
        }
        Ok(passes)
    }

    pub fn upsert_active_pass(&self, pass: &ActivePass) -> Result<(), ConfigError> {
        self.conn.execute(
            r#"
            INSERT INTO active_passes (rule_id, started_at_utc, expires_at_utc)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(rule_id) DO UPDATE SET
                started_at_utc = excluded.started_at_utc,
                expires_at_utc = excluded.expires_at_utc
            "#,
            params![pass.rule_id, pass.started_at_utc, pass.expires_at_utc],
        )?;
        Ok(())
    }

    pub fn delete_active_pass(&self, rule_id: &str) -> Result<(), ConfigError> {
        self.conn.execute(
            "DELETE FROM active_passes WHERE rule_id = ?1",
            params![rule_id],
        )?;
        Ok(())
    }

    pub fn clear_active_passes(&self) -> Result<(), ConfigError> {
        self.conn.execute("DELETE FROM active_passes", [])?;
        Ok(())
    }
}

pub fn default_db_path() -> Result<PathBuf, ConfigError> {
    let base = dirs::data_local_dir().ok_or(ConfigError::MissingDirectory("data_local_dir"))?;
    Ok(base.join("hyperlock").join("hyperlock.db"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn sessions_crud_and_cascade_friction_logs() {
        let db = Database::open_in_memory().expect("open in-memory db");

        let session = SessionRecord {
            id: "sess-1".to_string(),
            task_intent: "Implementar core de Hyperlock".to_string(),
            lock_level: 2,
            planned_mins: 45,
            focus_mins: 0,
            flow_mins: 0,
            started_at: "2026-12-02T10:00:00Z".to_string(),
            ended_at: None,
        };
        db.create_session(&session).expect("create session");

        let fetched = db
            .get_session("sess-1")
            .expect("query session")
            .expect("session exists");
        assert_eq!(fetched, session);

        assert!(db
            .update_session_progress("sess-1", 45, 15)
            .expect("update progress"));
        assert!(db
            .end_session("sess-1", 45, 22, "2026-12-02T11:07:00Z")
            .expect("end session"));

        let listed = db.list_sessions(10).expect("list sessions");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].focus_mins, 45);
        assert_eq!(listed[0].flow_mins, 22);
        assert_eq!(listed[0].ended_at.as_deref(), Some("2026-12-02T11:07:00Z"));

        let log = db
            .insert_friction_log(&NewFrictionLog {
                session_id: "sess-1".to_string(),
                target: "youtube.com".to_string(),
                reason: Some("Buscar referencia de Rust".to_string()),
                bypassed: false,
                created_at: "2026-12-02T10:25:00Z".to_string(),
            })
            .expect("insert friction log");
        assert_eq!(log.target, "youtube.com");
        assert!(!log.bypassed);

        let logs = db
            .list_friction_logs_for_session("sess-1")
            .expect("list logs");
        assert_eq!(logs.len(), 1);

        // Deleting session should cascade delete its friction logs.
        assert!(db.delete_session("sess-1").expect("delete session"));
        assert!(db.get_session("sess-1").expect("get deleted").is_none());
        assert!(db
            .list_friction_logs_for_session("sess-1")
            .expect("list cascaded logs")
            .is_empty());
    }

    #[test]
    fn block_rules_crud_and_upsert_by_pattern() {
        let db = Database::open_in_memory().expect("open in-memory db");

        let r1 = db
            .add_block_rule(&NewBlockRule {
                rule_type: RuleType::Domain,
                pattern: "YouTube.com".to_string(),
                list_mode: ListMode::Blacklist,
            })
            .expect("add domain rule");
        assert_eq!(r1.pattern, "youtube.com");
        assert_eq!(r1.rule_type, RuleType::Domain);
        assert_eq!(r1.list_mode, ListMode::Blacklist);

        let r2 = db
            .add_block_rule(&NewBlockRule {
                rule_type: RuleType::App,
                pattern: "code".to_string(),
                list_mode: ListMode::Allowlist,
            })
            .expect("add app rule");

        // Upserting same pattern updates rule_type/list_mode without error.
        let updated = db
            .add_block_rule(&NewBlockRule {
                rule_type: RuleType::Domain,
                pattern: "youtube.com".to_string(),
                list_mode: ListMode::Allowlist,
            })
            .expect("upsert rule");
        assert_eq!(updated.id, r1.id);
        assert_eq!(updated.list_mode, ListMode::Allowlist);

        let allow = db
            .list_block_rules_by_mode(ListMode::Allowlist)
            .expect("list allowlist");
        assert_eq!(allow.len(), 2);

        assert!(db.delete_block_rule(r2.id).expect("delete by id"));
        assert!(db
            .delete_block_rule_by_pattern("youtube.com")
            .expect("delete by pattern"));
        assert!(db.list_block_rules().expect("list empty").is_empty());
    }

    #[test]
    fn on_disk_sqlite_creates_wal_db_and_enforces_constraints() {
        let dir = std::env::temp_dir().join(format!("hyperlock_db_{}", Uuid::new_v4()));
        let db_path = dir.join("nested").join("hyperlock.db");

        let db = Database::open(&db_path).expect("open disk db");
        assert!(db_path.exists());

        // Invalid lock level must be rejected cleanly without panic.
        let invalid = SessionRecord {
            id: "bad-sess".to_string(),
            task_intent: "Test".to_string(),
            lock_level: 9,
            planned_mins: 25,
            focus_mins: 0,
            flow_mins: 0,
            started_at: "2026-12-02T10:00:00Z".to_string(),
            ended_at: None,
        };
        assert!(db.create_session(&invalid).is_err());

        // Foreign key must reject friction log for nonexistent session.
        let bad_log = NewFrictionLog {
            session_id: "missing-session".to_string(),
            target: "discord".to_string(),
            reason: None,
            bypassed: true,
            created_at: "2026-12-02T10:00:00Z".to_string(),
        };
        assert!(db.insert_friction_log(&bad_log).is_err());

        drop(db);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn operational_quota_state_and_active_passes_roundtrip_without_history() {
        let db = Database::open_in_memory().expect("open in-memory db");

        let s1 = RuleQuotaState {
            rule_id: "yt-quota".to_string(),
            cycle_start_utc: 1_700_000_000,
            completed_focus_cycles: 2,
            consumed_secs: 600,
        };
        db.upsert_quota_state(&s1).expect("upsert initial quota");

        let loaded = db.load_quota_states().expect("load quota states");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded["yt-quota"], s1);

        // Upsert on cycle rollover overwrites strictly in place (still 1 row, zero history).
        let s1_rollover = RuleQuotaState {
            rule_id: "yt-quota".to_string(),
            cycle_start_utc: 1_700_086_400,
            completed_focus_cycles: 0,
            consumed_secs: 0,
        };
        db.upsert_quota_state(&s1_rollover)
            .expect("overwrite on rollover");
        let loaded2 = db.load_quota_states().expect("reload quota states");
        assert_eq!(loaded2.len(), 1);
        assert_eq!(loaded2["yt-quota"], s1_rollover);

        db.delete_quota_state("yt-quota")
            .expect("delete quota state");
        assert!(db.load_quota_states().expect("empty").is_empty());

        // Active passes upsert / startup expired cleanup / delete / clear
        let expired_pass = ActivePass {
            rule_id: "yt-quota".to_string(),
            started_at_utc: 1_700_000_000,
            expires_at_utc: 1_700_000_600,
        };
        let live_pass = ActivePass {
            rule_id: "reddit-quota".to_string(),
            started_at_utc: 1_700_000_500,
            expires_at_utc: 1_700_001_100,
        };
        db.upsert_active_pass(&expired_pass).expect("upsert p1");
        db.upsert_active_pass(&live_pass).expect("upsert p2");

        let mut loaded_passes = db.load_active_passes().expect("load passes");
        assert_eq!(loaded_passes.len(), 2);

        let expired_ids = hyperlock_core::prune_expired_passes(&mut loaded_passes, 1_700_000_700);
        assert_eq!(expired_ids, vec!["yt-quota".to_string()]);
        for id in &expired_ids {
            db.delete_active_pass(id).expect("delete expired pass");
        }
        let remaining = db.load_active_passes().expect("remaining passes");
        assert_eq!(remaining, vec![live_pass]);

        db.clear_active_passes().expect("clear all active passes");
        assert!(db.load_active_passes().expect("empty").is_empty());
    }
}
