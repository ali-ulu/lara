use serde_json::Value;
use sqlx::SqlitePool;
use std::{fs, path::Path};

pub async fn import_saved(pool: &SqlitePool, root: &Path) -> Result<usize, String> {
    let mut entries = Vec::new();
    let meta = root.join("meta");
    for file in fs::read_dir(&meta).map_err(|e| format!("{}: {e}", meta.display()))? {
        let path = file.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let error = |e: std::io::Error| format!("{}: {e}", path.display());
        let data: Value = serde_json::from_str(&fs::read_to_string(&path).map_err(error)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if data["type"] != "XDTGraphVideo" {
            continue;
        }
        let sc = data["sc"].as_str().unwrap_or_default();
        if sc.is_empty()
            || !sc
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            || path.file_stem().and_then(|s| s.to_str()) != Some(sc)
        {
            return Err(format!("Geçersiz Instagram kodu: {}", path.display()));
        }
        let analysis = match fs::read_to_string(root.join("analysis").join(format!("{sc}.md"))) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.to_string()),
        };
        entries.push((data, analysis));
    }
    if entries.is_empty() {
        return Err("meta klasöründe Instagram video kaydı bulunamadı".into());
    }

    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    let mut inserted = 0;
    for (data, analysis) in entries {
        let sc = data["sc"].as_str().unwrap();
        let caption = data["caption"].as_str().unwrap_or_default().trim();
        let transcript = data["transcript"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let title = analysis
            .split_once("## Özet")
            .and_then(|(_, s)| s.trim().lines().next())
            .unwrap_or(caption);
        let summary = if analysis.is_empty() {
            String::new()
        } else {
            serde_json::json!({"summary": analysis}).to_string()
        };
        let result = sqlx::query(
            "INSERT INTO videos (platform,url,title,author,views,likes,hook,format,source,transcript,analysis_json)
             VALUES ('instagram',?,?,?,?,?,?,'Reels','lara-saved',?,?) ON CONFLICT(url) DO NOTHING"
        )
        .bind(format!("https://www.instagram.com/p/{sc}/"))
        .bind(title.chars().take(240).collect::<String>())
        .bind(data["owner"].as_str().unwrap_or_default())
        .bind(data["views"].as_i64())
        .bind(data["likes"].as_i64())
        .bind(transcript.trim().lines().next().unwrap_or_default().chars().take(160).collect::<String>())
        .bind(transcript)
        .bind(summary)
        .execute(&mut *tx).await.map_err(|e| e.to_string())?;
        inserted += result.rows_affected() as usize;
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(inserted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn saved_archive_import_is_idempotent() {
        let pool = crate::db::connect("sqlite::memory:").await;
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(root.join("meta")).unwrap();
        fs::create_dir_all(root.join("analysis")).unwrap();
        fs::write(
            root.join("meta/abc.json"),
            r#"{"sc":"abc","type":"XDTGraphVideo","transcript":[{"text":"Deneme"}]}"#,
        )
        .unwrap();
        fs::write(root.join("analysis/abc.md"), "## Özet\nKahve").unwrap();
        assert_eq!(import_saved(&pool, &root).await.unwrap(), 1);
        assert_eq!(import_saved(&pool, &root).await.unwrap(), 0);
        let row: (String, String, Option<i64>) =
            sqlx::query_as("SELECT title, transcript, views FROM videos")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(row, ("Kahve".into(), "Deneme".into(), None));
        fs::remove_dir_all(root).unwrap();
    }
}
