//! Meta Reklam Kütüphanesi (Ad Library) entegrasyonu.
//! graph.facebook.com/ads_archive üzerinden rakip reklamlarını arar.
//! Gereksinim: Ayarlar'da (veya META_ACCESS_TOKEN ortam degiskeni) ads_read yetkili token.

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdEntry {
    pub id: String,
    pub page_name: String,
    pub title: String,
    pub body: String,
    pub start_date: String,
    pub platforms: Vec<String>,
    pub snapshot_url: String,
    pub page_id: String,
}

pub async fn access_token(pool: &SqlitePool) -> Option<String> {
    crate::db::get_setting(pool, "META_ACCESS_TOKEN", "meta_access_token").await
}

pub async fn search_ads(
    pool: &SqlitePool,
    query: &str,
    country: &str,
    active_only: bool,
    limit: u32,
) -> Result<Vec<AdEntry>, String> {
    let token = access_token(pool).await.ok_or_else(|| {
        "Meta erişim token'ı tanımlı değil. Ayarlar (/ayarlar) sayfasından META_ACCESS_TOKEN ekleyin (ads_read yetkili sistem kullanıcısı veya kullanıcı token'ı).".to_string()
    })?;
    let country = if country.trim().is_empty() { "TR" } else { country.trim() };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let status = if active_only { "ACTIVE" } else { "ALL" };
    let resp = client
        .get("https://graph.facebook.com/v21.0/ads_archive")
        .query(&[
            ("access_token", token.as_str()),
            ("search_terms", query),
            ("ad_reached_countries", &format!("[\"{country}\"]")),
            ("ad_active_status", status),
            ("fields", "id,ad_creative_bodies,ad_creative_link_titles,page_name,page_id,ad_delivery_start_time,publisher_platforms,ad_snapshot_url"),
            ("limit", &limit.clamp(1, 50).to_string()),
        ])
        .send()
        .await
        .map_err(|e| format!("Meta Ad Library isteği başarısız: {e}"))?;
    let status_code = resp.status();
    let body: serde_json::Value = resp.json().await.map_err(|e| format!("Meta yanıtı okunamadı: {e}"))?;
    if !status_code.is_success() {
        return Err(format!(
            "Meta Ad Library hatası ({status_code}): {}",
            meta_error_message(&body)
        ));
    }
    Ok(ads_from_response(&body))
}

/// `data` dizisindeki her reklamı `AdEntry`'ye çevirir; alan eksikse varsayılana düşer.
fn ads_from_response(body: &serde_json::Value) -> Vec<AdEntry> {
    let Some(arr) = body.get("data").and_then(|d| d.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .map(|item| {
            let bodies = item.get("ad_creative_bodies").and_then(|v| v.as_array());
            let titles = item.get("ad_creative_link_titles").and_then(|v| v.as_array());
            let platforms = item
                .get("publisher_platforms")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).collect())
                .unwrap_or_default();
            AdEntry {
                id: item.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                page_name: item.get("page_name").and_then(|v| v.as_str()).unwrap_or("?").to_string(),
                title: titles.and_then(|t| t.first()).and_then(|t| t.as_str()).unwrap_or("").to_string(),
                body: bodies.and_then(|b| b.first()).and_then(|b| b.as_str()).unwrap_or("").to_string(),
                start_date: item.get("ad_delivery_start_time").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                platforms,
                snapshot_url: item.get("ad_snapshot_url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                page_id: item.get("page_id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            }
        })
        .collect()
}

fn meta_error_message(body: &serde_json::Value) -> &str {
    body.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or("bilinmeyen hata")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("bellek veritabani acilamadi");
        sqlx::query("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        pool
    }

    fn env_token_var() -> bool {
        std::env::var("META_ACCESS_TOKEN")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
    }

    #[tokio::test]
    async fn token_yokken_turkce_yonlendirme_hatasi_doner() {
        if env_token_var() {
            return; // ortam degiskeni ayarlıysa bu yol test edilemez
        }
        let pool = test_pool().await;
        let err = search_ads(&pool, "kahve", "", true, 10).await.unwrap_err();
        assert!(err.contains("token"), "{err}");
        assert!(err.contains("/ayarlar"), "{err}");
    }

    #[tokio::test]
    async fn access_token_ayarlar_tablosundan_okunur() {
        if env_token_var() {
            return;
        }
        let pool = test_pool().await;
        assert_eq!(access_token(&pool).await, None);
        sqlx::query("INSERT INTO settings (key, value) VALUES ('meta_access_token', ' abc123 ')")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(access_token(&pool).await, Some("abc123".into()));
    }

    #[test]
    fn yanit_tum_alanlari_esler() {
        let body = json!({
            "data": [{
                "id": "ad-1",
                "page_name": "Kahve Dukkani",
                "ad_creative_link_titles": ["Ilk baslik", "Ikinci baslik"],
                "ad_creative_bodies": ["Govde metni", "Yedek govde"],
                "ad_delivery_start_time": "2026-01-02",
                "publisher_platforms": ["facebook", "instagram"],
                "ad_snapshot_url": "https://fb.me/1",
                "page_id": "99"
            }]
        });
        let ads = ads_from_response(&body);
        assert_eq!(ads.len(), 1);
        let ad = &ads[0];
        assert_eq!(ad.id, "ad-1");
        assert_eq!(ad.page_name, "Kahve Dukkani");
        assert_eq!(ad.title, "Ilk baslik");
        assert_eq!(ad.body, "Govde metni");
        assert_eq!(ad.start_date, "2026-01-02");
        assert_eq!(ad.platforms, vec!["facebook", "instagram"]);
        assert_eq!(ad.snapshot_url, "https://fb.me/1");
        assert_eq!(ad.page_id, "99");
    }

    #[test]
    fn eksik_alanlar_varsayilana_duser() {
        let ads = ads_from_response(&json!({"data": [{}]}));
        let ad = &ads[0];
        assert_eq!(ad.id, "");
        assert_eq!(ad.page_name, "?");
        assert_eq!(ad.title, "");
        assert_eq!(ad.body, "");
        assert_eq!(ad.start_date, "");
        assert!(ad.platforms.is_empty());
        assert_eq!(ad.snapshot_url, "");
        assert_eq!(ad.page_id, "");
    }

    #[test]
    fn data_yoksa_veya_dizi_degilse_bos_doner() {
        assert!(ads_from_response(&json!({})).is_empty());
        assert!(ads_from_response(&json!({"data": []})).is_empty());
        assert!(ads_from_response(&json!({"data": {"id": "x"}})).is_empty());
        assert!(ads_from_response(&json!(null)).is_empty());
    }

    #[test]
    fn dizi_disi_platformlar_atlanir() {
        let ads = ads_from_response(&json!({
            "data": [{"publisher_platforms": ["facebook", 42, null, "instagram"]}]
        }));
        assert_eq!(ads[0].platforms, vec!["facebook", "instagram"]);
    }

    #[test]
    fn birden_fazla_reklam_sirayi_korur() {
        let ads = ads_from_response(&json!({"data": [{"id": "a"}, {"id": "b"}, {"id": "c"}]}));
        let ids: Vec<&str> = ads.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b", "c"]);
    }

    #[test]
    fn meta_hata_mesaji_okunur() {
        assert_eq!(meta_error_message(&json!({"error": {"message": "kotu token"}})), "kotu token");
        assert_eq!(meta_error_message(&json!({"error": {}})), "bilinmeyen hata");
        assert_eq!(meta_error_message(&json!({"error": {"message": 5}})), "bilinmeyen hata");
        assert_eq!(meta_error_message(&json!(null)), "bilinmeyen hata");
    }
}
