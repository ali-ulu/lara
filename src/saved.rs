//! Kaydedilenler / koleksiyon: viral video, rakip reklamı, carousel ve serbest kartlar.

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedItem {
    pub id: i64,
    pub kind: String,
    pub ref_id: Option<i64>,
    pub payload: String,
    pub note: String,
    pub created_at: String,
}

pub async fn ensure_schema(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS saved_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL,
            ref_id INTEGER,
            payload TEXT NOT NULL DEFAULT '{}',
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )"#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn save(pool: &SqlitePool, kind: &str, ref_id: Option<i64>, payload: &str, note: &str) -> Result<i64, sqlx::Error> {
    let res = sqlx::query("INSERT INTO saved_items (kind, ref_id, payload, note) VALUES (?, ?, ?, ?)")
        .bind(kind)
        .bind(ref_id)
        .bind(payload)
        .bind(note)
        .execute(pool)
        .await?;
    Ok(res.last_insert_rowid())
}

pub async fn remove(pool: &SqlitePool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM saved_items WHERE id = ?").bind(id).execute(pool).await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool, kind: Option<&str>, limit: i64) -> Result<Vec<SavedItem>, sqlx::Error> {
    match kind {
        Some(k) => sqlx::query_as::<_, (i64, String, Option<i64>, String, String, String)>(
            "SELECT id, kind, ref_id, payload, note, created_at FROM saved_items WHERE kind = ? ORDER BY id DESC LIMIT ?",
        )
        .bind(k)
        .bind(limit)
        .fetch_all(pool)
        .await
        .map(|v| v.into_iter().map(|(id, kind, ref_id, payload, note, created_at)| SavedItem { id, kind, ref_id, payload, note, created_at }).collect()),
        None => sqlx::query_as::<_, (i64, String, Option<i64>, String, String, String)>(
            "SELECT id, kind, ref_id, payload, note, created_at FROM saved_items ORDER BY id DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(pool)
        .await
        .map(|v| v.into_iter().map(|(id, kind, ref_id, payload, note, created_at)| SavedItem { id, kind, ref_id, payload, note, created_at }).collect()),
    }
}

pub async fn exists_for(pool: &SqlitePool, kind: &str, ref_id: i64) -> bool {
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM saved_items WHERE kind = ? AND ref_id = ?")
        .bind(kind)
        .bind(ref_id)
        .fetch_one(pool)
        .await
        .map(|n| n > 0)
        .unwrap_or(false)
}
