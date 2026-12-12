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
        let msg = body.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or("bilinmeyen hata");
        return Err(format!("Meta Ad Library hatası ({status_code}): {msg}"));
    }
    let mut out = Vec::new();
    if let Some(arr) = body.get("data").and_then(|d| d.as_array()) {
        for item in arr {
            let bodies = item.get("ad_creative_bodies").and_then(|v| v.as_array());
            let titles = item.get("ad_creative_link_titles").and_then(|v| v.as_array());
            let platforms = item.get("publisher_platforms").and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).collect())
                .unwrap_or_default();
            out.push(AdEntry {
                id: item.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                page_name: item.get("page_name").and_then(|v| v.as_str()).unwrap_or("?").to_string(),
                title: titles.and_then(|t| t.first()).and_then(|t| t.as_str()).unwrap_or("").to_string(),
                body: bodies.and_then(|b| b.first()).and_then(|b| b.as_str()).unwrap_or("").to_string(),
                start_date: item.get("ad_delivery_start_time").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                platforms,
                snapshot_url: item.get("ad_snapshot_url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                page_id: item.get("page_id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            });
        }
    }
    Ok(out)
}
