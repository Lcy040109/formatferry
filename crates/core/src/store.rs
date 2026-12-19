//! SQLite 持久化：任务历史、设置键值。无网络、无遥测。
//!
//! 采用“索引列 + JSON 载荷”的混合结构：常用查询走索引列，任务字段演进不需要迁移。
//! `PRAGMA journal_mode=WAL`、`synchronous=NORMAL`，兼顾断电安全与写入性能。

use crate::error::CoreError;
use crate::model::{now_rfc3339, Job, JobState};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

#[derive(Serialize, Clone, Debug, Default)]
pub struct JobStats {
    pub total: u64,
    pub succeeded: u64,
    pub failed: u64,
    pub cancelled: u64,
    pub running: u64,
    pub queued: u64,
}

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::from_conn(conn)
    }

    pub fn open_in_memory() -> Result<Self, CoreError> {
        Self::from_conn(Connection::open_in_memory()?)
    }

    fn from_conn(conn: Connection) -> Result<Self, CoreError> {
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS jobs (
                 id TEXT PRIMARY KEY,
                 op TEXT NOT NULL,
                 engine TEXT NOT NULL,
                 state TEXT NOT NULL,
                 priority INTEGER NOT NULL,
                 progress INTEGER NOT NULL,
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL,
                 payload TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_jobs_created ON jobs(created_at DESC);
             CREATE INDEX IF NOT EXISTS idx_jobs_state ON jobs(state);
             CREATE TABLE IF NOT EXISTS kv (
                 k TEXT PRIMARY KEY,
                 v TEXT NOT NULL
             );",
        )?;
        Ok(Store {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, CoreError> {
        self.conn
            .lock()
            .map_err(|_| CoreError::Invalid("store mutex poisoned".into()))
    }

    pub fn upsert(&self, job: &Job) -> Result<(), CoreError> {
        let payload = serde_json::to_string(job)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO jobs (id, op, engine, state, priority, progress, created_at, updated_at, payload)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(id) DO UPDATE SET
               state=excluded.state,
               progress=excluded.progress,
               updated_at=excluded.updated_at,
               payload=excluded.payload",
            params![
                job.id,
                job.op,
                job.engine,
                job.state.as_str(),
                job.priority,
                job.progress,
                job.created_at,
                job.updated_at,
                payload
            ],
        )?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Option<Job>, CoreError> {
        let conn = self.lock()?;
        let payload: Option<String> = conn
            .query_row("SELECT payload FROM jobs WHERE id = ?1", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        match payload {
            Some(p) => Ok(Some(serde_json::from_str(&p)?)),
            None => Ok(None),
        }
    }

    pub fn list(&self, limit: usize, states: Option<&[JobState]>) -> Result<Vec<Job>, CoreError> {
        let conn = self.lock()?;
        let mut jobs = Vec::new();
        match states {
            Some(filter) if !filter.is_empty() => {
                let placeholders = vec!["?"; filter.len()].join(",");
                let sql = format!(
                    "SELECT payload FROM jobs WHERE state IN ({placeholders}) ORDER BY created_at DESC LIMIT ?{}",
                    filter.len() + 1
                );
                let mut stmt = conn.prepare(&sql)?;
                let mut values: Vec<rusqlite::types::Value> = filter
                    .iter()
                    .map(|s| rusqlite::types::Value::Text(s.as_str().into()))
                    .collect();
                values.push(rusqlite::types::Value::Integer(limit as i64));
                let rows = stmt.query_map(rusqlite::params_from_iter(values), |r| {
                    r.get::<_, String>(0)
                })?;
                for row in rows {
                    jobs.push(serde_json::from_str(&row?)?);
                }
            }
            _ => {
                let mut stmt =
                    conn.prepare("SELECT payload FROM jobs ORDER BY created_at DESC LIMIT ?1")?;
                let rows = stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0))?;
                for row in rows {
                    jobs.push(serde_json::from_str(&row?)?);
                }
            }
        }
        Ok(jobs)
    }

    pub fn queue_snapshot(&self) -> Result<Vec<Job>, CoreError> {
        self.list(500, Some(&[JobState::Queued, JobState::Running]))
    }

    /// 进程重启后，库里残留的 Queued/Running 记录不可能再被执行：
    /// 统一落成 Failed 并写入原因，避免界面永远显示“进行中”的假状态。
    pub fn fail_interrupted(&self, reason: &str) -> Result<usize, CoreError> {
        let now = crate::model::now_rfc3339();
        let conn = self.lock()?;
        let n = conn.execute(
            "UPDATE jobs SET state = 'Failed', error = ?1, message = 'interrupted', finished_at = ?2, updated_at = ?2
             WHERE state IN ('Queued','Running')",
            params![reason, now],
        )?;
        Ok(n)
    }

    pub fn delete(&self, id: &str) -> Result<(), CoreError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM jobs WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// 清理已完成的历史记录（默认保留最近 200 条）。只删记录，不删用户文件。
    pub fn clear_history(&self, keep_recent: usize) -> Result<usize, CoreError> {
        let conn = self.lock()?;
        let deleted = conn.execute(
            "DELETE FROM jobs WHERE state IN ('succeeded','failed','cancelled')
             AND id NOT IN (
               SELECT id FROM jobs ORDER BY created_at DESC LIMIT ?1
             )",
            params![keep_recent as i64],
        )?;
        Ok(deleted)
    }

    pub fn stats(&self) -> Result<JobStats, CoreError> {
        let conn = self.lock()?;
        let mut stats = JobStats::default();
        let mut stmt = conn.prepare("SELECT state, COUNT(*) FROM jobs GROUP BY state")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (state, count) = row?;
            let count = count as u64;
            stats.total += count;
            match state.as_str() {
                "succeeded" => stats.succeeded = count,
                "failed" => stats.failed = count,
                "cancelled" => stats.cancelled = count,
                "running" => stats.running = count,
                "queued" => stats.queued = count,
                _ => {}
            }
        }
        Ok(stats)
    }

    pub fn kv_set(&self, key: &str, value: &str) -> Result<(), CoreError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO kv (k, v) VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn kv_get(&self, key: &str) -> Result<Option<String>, CoreError> {
        let conn = self.lock()?;
        Ok(conn
            .query_row("SELECT v FROM kv WHERE k = ?1", params![key], |r| r.get(0))
            .optional()?)
    }

    pub fn touch(&self, job: &mut Job) {
        job.updated_at = now_rfc3339();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, OperationInfo};
    use serde_json::Map;
    use std::path::PathBuf;

    fn sample_op() -> OperationInfo {
        OperationInfo {
            id: "test.op".into(),
            engine: "test".into(),
            category: Category::Image,
            title_zh: "测试".into(),
            title_en: "Test".into(),
            input_min: 1,
            input_max: 1,
            input_exts: vec!["png".into()],
            output_ext: "jpg".into(),
            param_specs: vec![],
            quality_note_zh: None,
            quality_note_en: None,
        }
    }

    #[test]
    fn roundtrip_job() {
        let store = Store::open_in_memory().unwrap();
        let mut job = Job::new(
            &sample_op(),
            vec![PathBuf::from("/tmp/a.png")],
            PathBuf::from("/tmp/out"),
            Map::new(),
            0,
        );
        store.upsert(&job).unwrap();
        job.progress = 42;
        job.state = JobState::Running;
        store.upsert(&job).unwrap();
        let loaded = store.get(&job.id).unwrap().unwrap();
        assert_eq!(loaded.progress, 42);
        assert_eq!(loaded.state, JobState::Running);
        assert_eq!(store.list(10, None).unwrap().len(), 1);
        let stats = store.stats().unwrap();
        assert_eq!(stats.total, 1);
        assert_eq!(stats.running, 1);
    }

    #[test]
    fn kv_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        assert!(store.kv_get("theme").unwrap().is_none());
        store.kv_set("theme", "dark").unwrap();
        store.kv_set("theme", "light").unwrap();
        assert_eq!(store.kv_get("theme").unwrap().unwrap(), "light");
    }
}
