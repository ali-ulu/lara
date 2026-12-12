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

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    // Tek baglanti: sqlite::memory: her baglantiya ayri veritabani acar.
    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("bellek veritabani acilamadi");
        ensure_schema(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn ensure_schema_iki_kez_cagrilabilir() {
        let pool = test_pool().await;
        ensure_schema(&pool).await.unwrap();
        assert!(list(&pool, None, 10).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn list_yeniden_eskiye_siralar_ve_limit_uygular() {
        let pool = test_pool().await;
        for n in 1..=3 {
            save(&pool, "video", Some(n), &format!("{{\"n\":{n}}}"), "").await.unwrap();
        }
        let all = list(&pool, None, 10).await.unwrap();
        let ids: Vec<i64> = all.iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![3, 2, 1]);
        assert_eq!(list(&pool, None, 2).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn list_kind_ile_filtreler() {
        let pool = test_pool().await;
        save(&pool, "video", Some(1), "{}", "").await.unwrap();
        save(&pool, "ad", Some(2), "{}", "").await.unwrap();
        save(&pool, "video", Some(3), "{}", "").await.unwrap();
        let videos = list(&pool, Some("video"), 10).await.unwrap();
        assert_eq!(videos.len(), 2);
        assert!(videos.iter().all(|i| i.kind == "video"));
        assert_eq!(list(&pool, Some("yok"), 10).await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn save_alanlari_ve_varsayilanlari_korur() {
        let pool = test_pool().await;
        let id = save(&pool, "not", None, "{\"a\":1}", "deneme").await.unwrap();
        let items = list(&pool, None, 1).await.unwrap();
        assert_eq!(items[0].id, id);
        assert_eq!(items[0].ref_id, None);
        assert_eq!(items[0].payload, "{\"a\":1}");
        assert_eq!(items[0].note, "deneme");
        assert!(!items[0].created_at.is_empty());
    }

    #[tokio::test]
    async fn exists_for_kayit_eklenince_true_silinince_false() {
        let pool = test_pool().await;
        assert!(!exists_for(&pool, "video", 7).await);
        save(&pool, "video", Some(7), "{}", "").await.unwrap();
        assert!(exists_for(&pool, "video", 7).await);
        assert!(!exists_for(&pool, "ad", 7).await);
    }

    #[tokio::test]
    async fn remove_yalnizca_hedef_kaydi_siler() {
        let pool = test_pool().await;
        let keep = save(&pool, "video", Some(1), "{}", "").await.unwrap();
        let drop = save(&pool, "video", Some(2), "{}", "").await.unwrap();
        remove(&pool, drop).await.unwrap();
        let left = list(&pool, None, 10).await.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, keep);
    }
}
