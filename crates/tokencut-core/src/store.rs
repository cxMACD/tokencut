use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use serde::Serialize;
use thiserror::Error;

use crate::compressor::CompressionOutcome;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub chunk_id: i64,
    pub source: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArchiveEvent {
    pub id: i64,
    pub source: String,
    pub kind: String,
    pub original_bytes: usize,
    pub compressed_bytes: usize,
    pub saved_tokens: usize,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SavingsSummary {
    pub total_events: usize,
    pub total_original_bytes: usize,
    pub total_compressed_bytes: usize,
    pub total_original_tokens: usize,
    pub total_compressed_tokens: usize,
    pub saved_tokens: usize,
    pub saved_ratio: f64,
    pub estimated_usd_saved: f64,
}

pub struct ContextStore {
    conn: Connection,
}

pub fn default_db_path() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    home.join(".tokencut").join("tokencut.db")
}

impl ContextStore {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if path != Path::new(":memory:") {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)?;
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        let _ = conn.pragma_update(None, "busy_timeout", 5000);
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS chunks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(
                chunk_id UNINDEXED,
                source,
                content
            );
            CREATE TABLE IF NOT EXISTS savings_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source TEXT NOT NULL,
                kind TEXT NOT NULL,
                original_bytes INTEGER NOT NULL,
                compressed_bytes INTEGER NOT NULL,
                original_tokens INTEGER NOT NULL,
                compressed_tokens INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    pub fn record_and_store(
        &self,
        source: &str,
        raw_text: &str,
        outcome: &CompressionOutcome,
    ) -> Result<i64, StoreError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO chunks (source, content, created_at) VALUES (?1, ?2, ?3)",
            params![source, raw_text, now],
        )?;
        let chunk_id = tx.last_insert_rowid();

        tx.execute(
            "INSERT INTO chunks_fts (chunk_id, source, content) VALUES (?1, ?2, ?3)",
            params![chunk_id, source, raw_text],
        )?;

        let kind_str = serde_json::to_string(&outcome.kind).unwrap_or_else(|_| "plain_text".into());
        tx.execute(
            "INSERT INTO savings_log (source, kind, original_bytes, compressed_bytes, original_tokens, compressed_tokens, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                source,
                kind_str.trim_matches('"'),
                outcome.original_bytes as i64,
                outcome.compressed_bytes as i64,
                outcome.original_tokens_est as i64,
                outcome.compressed_tokens_est as i64,
                now
            ],
        )?;
        tx.commit()?;

        Ok(chunk_id)
    }

    pub fn clear_all(&self) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch("DELETE FROM chunks; DELETE FROM chunks_fts; DELETE FROM savings_log;")?;
        tx.commit()?;
        Ok(())
    }

    pub fn read_chunk(&self, chunk_id: i64, offset: usize, limit: usize) -> Result<Option<String>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT content FROM chunks WHERE id = ?1")?;
        let mut rows = stmt.query(params![chunk_id])?;
        if let Some(row) = rows.next()? {
            let full: String = row.get(0)?;
            let slice: String = full.chars().skip(offset).take(limit.max(100)).collect();
            Ok(Some(slice))
        } else {
            Ok(None)
        }
    }

    pub fn search_chunks(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, StoreError> {
        let cap = limit.clamp(1, 30) as i64;
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }

        // 先用 FTS5 BM25 搜索；若查询含特殊操作符报错，自动回退 LIKE 模糊搜索
        let fts_query = q
            .split_whitespace()
            .map(|w| format!("\"{}\"", w.replace('"', "")))
            .collect::<Vec<_>>()
            .join(" OR ");

        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT chunk_id, source, snippet(chunks_fts, 2, '[', ']', '...', 24)
             FROM chunks_fts WHERE chunks_fts MATCH ?1 ORDER BY bm25(chunks_fts) LIMIT ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![fts_query, cap], |r| {
                Ok(SearchHit {
                    chunk_id: r.get(0)?,
                    source: r.get(1)?,
                    snippet: r.get(2)?,
                })
            }) {
                let hits: Vec<SearchHit> = rows.filter_map(Result::ok).collect();
                if !hits.is_empty() {
                    return Ok(hits);
                }
            }
        }

        let pat = format!("%{q}%");
        let mut stmt = self.conn.prepare(
            "SELECT id, source, substr(content, 1, 240) FROM chunks WHERE content LIKE ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pat, cap], |r| {
            Ok(SearchHit {
                chunk_id: r.get(0)?,
                source: r.get(1)?,
                snippet: r.get(2)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn list_recent_events(&self, limit: usize) -> Result<Vec<ArchiveEvent>, StoreError> {
        let cap = limit.clamp(1, 100) as i64;
        let mut stmt = self.conn.prepare(
            "SELECT id, source, kind, original_bytes, compressed_bytes, original_tokens, compressed_tokens, created_at
             FROM savings_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![cap], |r| {
            let ot: i64 = r.get(5)?;
            let ct: i64 = r.get(6)?;
            Ok(ArchiveEvent {
                id: r.get(0)?,
                source: r.get(1)?,
                kind: r.get(2)?,
                original_bytes: r.get::<_, i64>(3)?.max(0) as usize,
                compressed_bytes: r.get::<_, i64>(4)?.max(0) as usize,
                saved_tokens: ot.saturating_sub(ct).max(0) as usize,
                created_at: r.get(7)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn get_stats(&self) -> Result<SavingsSummary, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT COUNT(*), COALESCE(SUM(original_bytes),0), COALESCE(SUM(compressed_bytes),0),
                    COALESCE(SUM(original_tokens),0), COALESCE(SUM(compressed_tokens),0)
             FROM savings_log",
        )?;
        let (cnt, orig_b, comp_b, orig_t, comp_t): (i64, i64, i64, i64, i64) =
            stmt.query_row([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;

        let orig_b = orig_b.max(0) as usize;
        let comp_b = comp_b.max(0) as usize;
        let orig_t = orig_t.max(0) as usize;
        let comp_t = comp_t.max(0) as usize;
        let saved_tokens = orig_t.saturating_sub(comp_t);
        let saved_ratio = if orig_b == 0 {
            0.0
        } else {
            ((orig_b.saturating_sub(comp_b)) as f64) / (orig_b as f64)
        };
        // 按 $3 / 1M input tokens (Claude Sonnet / GPT-4o 量级) 估算节省费用
        let estimated_usd_saved = (saved_tokens as f64) * 3.0 / 1_000_000.0;

        Ok(SavingsSummary {
            total_events: cnt.max(0) as usize,
            total_original_bytes: orig_b,
            total_compressed_bytes: comp_b,
            total_original_tokens: orig_t,
            total_compressed_tokens: comp_t,
            saved_tokens,
            saved_ratio,
            estimated_usd_saved,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compressor::compress;

    #[test]
    fn fts5_stores_searches_reads_and_aggregates_savings() {
        let store = ContextStore::open(Path::new(":memory:")).unwrap();
        let raw = format!(
            "{}\nerror[E0425]: cannot find value `secret_token` in this scope\n  --> src/auth.rs:88:5\n",
            "   Compiling dep v1.0\n".repeat(40)
        );
        let out = compress(&raw, 200);
        let cid = store.record_and_store("cargo_test", &raw, &out).unwrap();
        assert!(cid > 0);

        let hits = store.search_chunks("secret_token", 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].chunk_id, cid);
        assert!(hits[0].snippet.contains("secret_token"));

        let slice = store.read_chunk(cid, 0, 500).unwrap().unwrap();
        assert!(slice.contains("Compiling dep"));

        let stats = store.get_stats().unwrap();
        assert_eq!(stats.total_events, 1);
        assert!(stats.saved_tokens > 0);
        assert!(stats.saved_ratio > 0.5);

        store.clear_all().unwrap();
        assert_eq!(store.get_stats().unwrap().total_events, 0);
        assert!(store.search_chunks("secret_token", 5).unwrap().is_empty());
    }
}
