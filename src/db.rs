use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::str::FromStr;

pub async fn get_setting(pool: &SqlitePool, env_key: &str, db_key: &str) -> Option<String> {
    if !env_key.is_empty()
        && let Ok(v) = std::env::var(env_key)
    {
        let t = v.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    match sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(db_key)
        .fetch_optional(pool)
        .await
    {
        Ok(v) => v
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        Err(e) => {
            eprintln!("DB hatasi (settings {db_key}): {e}");
            None
        }
    }
}

pub async fn connect(url: &str) -> SqlitePool {
    let opts = SqliteConnectOptions::from_str(url)
        .expect("gecersiz DATABASE_URL")
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await
        .expect("veritabanina baglanilamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS projects (
            id           INTEGER PRIMARY KEY AUTOINCREMENT,
            name         TEXT NOT NULL,
            product_desc TEXT NOT NULL DEFAULT '',
            niche        TEXT NOT NULL DEFAULT '',
            brand_style  TEXT NOT NULL DEFAULT '',
            memory_notes TEXT NOT NULL DEFAULT '',
            created_at   TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("projects tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS videos (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            platform      TEXT NOT NULL DEFAULT 'tiktok',
            url           TEXT NOT NULL UNIQUE,
            title         TEXT NOT NULL DEFAULT '',
            author        TEXT NOT NULL DEFAULT '',
            views            INTEGER,
            likes            INTEGER,
            author_avg_views INTEGER,
            hook          TEXT NOT NULL DEFAULT '',
            format        TEXT NOT NULL DEFAULT '',
            niche         TEXT NOT NULL DEFAULT '',
            language      TEXT NOT NULL DEFAULT '',
            difficulty    TEXT NOT NULL DEFAULT '',
            sells_product INTEGER NOT NULL DEFAULT 0,
            transcript    TEXT NOT NULL DEFAULT '',
            analysis_json TEXT NOT NULL DEFAULT '',
            source        TEXT NOT NULL DEFAULT 'manual',
            fetched_at    TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("videos tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS embeddings (
            video_id   INTEGER PRIMARY KEY REFERENCES videos(id) ON DELETE CASCADE,
            dim        INTEGER NOT NULL,
            vec        BLOB NOT NULL,
            provider   TEXT NOT NULL DEFAULT 'local-v1'
        )",
    )
    .execute(&pool)
    .await
    .expect("embeddings tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS settings (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .expect("settings tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS scripts (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id  INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            video_id    INTEGER REFERENCES videos(id) ON DELETE SET NULL,
            structure   TEXT NOT NULL DEFAULT '',
            title       TEXT NOT NULL,
            body        TEXT NOT NULL,
            score_json  TEXT NOT NULL DEFAULT '',
            created_at  TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("scripts tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS messages (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            role        TEXT NOT NULL,
            content     TEXT NOT NULL,
            created_at  TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("messages tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS renders (
            id             INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id     INTEGER REFERENCES projects(id) ON DELETE SET NULL,
            script_id      INTEGER REFERENCES scripts(id) ON DELETE SET NULL,
            template       TEXT NOT NULL DEFAULT 'hook_cta',
            hook           TEXT NOT NULL DEFAULT '',
            cta            TEXT NOT NULL DEFAULT '',
            captions       TEXT NOT NULL DEFAULT '',
            comment_author TEXT NOT NULL DEFAULT '',
            comment_text   TEXT NOT NULL DEFAULT '',
            input_path     TEXT NOT NULL,
            output_name    TEXT,
            status         TEXT NOT NULL DEFAULT 'queued',
            remove_silence INTEGER NOT NULL DEFAULT 0,
            error          TEXT,
            created_at     TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("renders tablosu olusturulamadi");

    // shortcut: tek kullanicili localhost SQLite'da token'lar duz metin saklaniyor, VPS'e cikildiginda AES-GCM ile sifrele
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS accounts (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            platform      TEXT NOT NULL,
            handle        TEXT NOT NULL DEFAULT '',
            external_id   TEXT NOT NULL DEFAULT '',
            access_token  TEXT NOT NULL,
            refresh_token TEXT NOT NULL DEFAULT '',
            expires_at    TEXT,
            created_at    TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("accounts tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS posts (
            id               INTEGER PRIMARY KEY AUTOINCREMENT,
            render_id        INTEGER REFERENCES renders(id) ON DELETE SET NULL,
            account_id       INTEGER REFERENCES accounts(id) ON DELETE SET NULL,
            platform         TEXT NOT NULL,
            caption          TEXT NOT NULL DEFAULT '',
            external_post_id TEXT NOT NULL DEFAULT '',
            mode             TEXT NOT NULL DEFAULT 'draft',
            status           TEXT NOT NULL DEFAULT 'queued',
            views            INTEGER,
            likes            INTEGER,
            error            TEXT,
            posted_at        TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("posts tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS strategies (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id  INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            body        TEXT NOT NULL,
            created_at  TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("strategies tablosu olusturulamadi");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS competitors (
            id              INTEGER PRIMARY KEY AUTOINCREMENT,
            platform        TEXT NOT NULL DEFAULT 'tiktok',
            handle          TEXT NOT NULL,
            niche           TEXT NOT NULL DEFAULT '',
            min_views       INTEGER NOT NULL DEFAULT 100000,
            last_checked_at TEXT,
            created_at      TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .execute(&pool)
    .await
    .expect("competitors tablosu olusturulamadi");

    for stmt in [
        "ALTER TABLE renders ADD COLUMN script_id INTEGER REFERENCES scripts(id) ON DELETE SET NULL",
        "ALTER TABLE renders ADD COLUMN comment_author TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE renders ADD COLUMN comment_text TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE projects ADD COLUMN brand_style TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE projects ADD COLUMN memory_notes TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE videos ADD COLUMN language TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE videos ADD COLUMN difficulty TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE videos ADD COLUMN sells_product INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE videos ADD COLUMN author_avg_views INTEGER",
        "ALTER TABLE scripts ADD COLUMN structure TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE scripts ADD COLUMN score_json TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE renders ADD COLUMN remove_silence INTEGER NOT NULL DEFAULT 0",
    ] {
        let _ = sqlx::query(stmt).execute(&pool).await;
    }

    pool
}
