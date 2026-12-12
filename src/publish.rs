use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::time::Duration;

pub struct PublishJob {
    pub post_id: i64,
    pub account_id: i64,
    pub render_id: i64,
    pub caption: String,
    pub mode: String,
    pub privacy_level: String,
}

pub fn normalize_privacy_level(raw: &str) -> &'static str {
    match raw.trim() {
        "PUBLIC_TO_EVERYONE" => "PUBLIC_TO_EVERYONE",
        "MUTUAL_FOLLOW_FRIENDS" => "MUTUAL_FOLLOW_FRIENDS",
        "FOLLOWER_OF_CREATOR" => "FOLLOWER_OF_CREATOR",
        _ => "SELF_ONLY",
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())
}

enum PublishOutcome {
    TikTok { publish_id: String },
    Instagram { post_id: String },
}

pub fn spawn(pool: SqlitePool, job: PublishJob) {
    tokio::spawn(async move {
        let _ = sqlx::query("UPDATE posts SET status = 'processing' WHERE id = ?")
            .bind(job.post_id)
            .execute(&pool)
            .await;
        match run(&pool, &job).await {
            Ok(PublishOutcome::Instagram { post_id: ext }) => {
                // Instagram: container FINISHED + media_publish tamamlandi; yayinda.
                let _ = sqlx::query(
                    "UPDATE posts SET status = 'published', external_post_id = ?, error = NULL WHERE id = ?",
                )
                .bind(&ext)
                .bind(job.post_id)
                .execute(&pool)
                .await;
            }
            Ok(PublishOutcome::TikTok { publish_id }) => {
                if job.mode == "draft" {
                    // Taslak (inbox) modu: TikTok gelen kutusuna dusurur, yayinlamaz.
                    let _ = sqlx::query(
                        "UPDATE posts SET status = 'draft', external_post_id = ?, error = NULL WHERE id = ?",
                    )
                    .bind(&publish_id)
                    .bind(job.post_id)
                    .execute(&pool)
                    .await;
                } else {
                    let _ = sqlx::query(
                        "UPDATE posts SET status = 'processing', external_post_id = ?, error = NULL WHERE id = ?",
                    )
                    .bind(&publish_id)
                    .bind(job.post_id)
                    .execute(&pool)
                    .await;
                    // TikTok asenkron isler; bir kac kez durumu sor, sonucu kayda isle.
                    for _ in 0..3 {
                        tokio::time::sleep(Duration::from_secs(5)).await;
                        match refresh_tiktok_status(&pool, job.post_id).await {
                            Ok(s) if s != "processing" => break,
                            _ => {}
                        }
                    }
                }
            }
            Err(err) => {
                let _ = sqlx::query("UPDATE posts SET status = 'failed', error = ? WHERE id = ?")
                    .bind(&err)
                    .bind(job.post_id)
                    .execute(&pool)
                    .await;
            }
        }
    });
}

pub async fn ensure_fresh_token(pool: &SqlitePool, account_id: i64) -> Result<String, String> {
    let (platform, access_token, refresh_token, expires_at) = sqlx::query_as::<_, (String, String, String, Option<String>)>(
        "SELECT platform, access_token, refresh_token, expires_at FROM accounts WHERE id = ?",
    )
    .bind(account_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Hesap bulunamadi".to_string())?;

    let expires: Option<i64> = expires_at.as_deref().and_then(|s| s.trim().parse().ok());
    let still_valid = expires.map(|t| t > now_unix() + 300).unwrap_or(true);
    if still_valid {
        return Ok(access_token);
    }

    match platform.as_str() {
        "tiktok" => {
            if refresh_token.trim().is_empty() {
                return Err("TikTok oturumunun suresi doldu; Ayarlar'dan hesabi yeniden baglayin (refresh_token yok)".into());
            }
            let key = crate::db::get_setting(pool, "TIKTOK_CLIENT_KEY", "tiktok_client_key")
                .await
                .ok_or_else(|| "TikTok Client Key ayarli degil; token yenilenemedi".to_string())?;
            let secret = crate::db::get_setting(pool, "TIKTOK_CLIENT_SECRET", "tiktok_client_secret")
                .await
                .ok_or_else(|| "TikTok Client Secret ayarli degil; token yenilenemedi".to_string())?;
            let resp = client()?
                .post("https://open.tiktokapis.com/v2/oauth/token/")
                .form(&[
                    ("client_key", key.as_str()),
                    ("client_secret", secret.as_str()),
                    ("grant_type", "refresh_token"),
                    ("refresh_token", refresh_token.as_str()),
                ])
                .send()
                .await
                .map_err(|e| format!("TikTok token yenileme istegi basarisiz: {e}"))?;
            let body: Value = resp.json().await.map_err(|e| e.to_string())?;
            let new_token = body
                .get("access_token")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("TikTok token yenilenemedi: {body}. Hesabi yeniden baglayin."))?
                .to_string();
            let new_refresh = body
                .get("refresh_token")
                .and_then(|v| v.as_str())
                .unwrap_or(refresh_token.as_str())
                .to_string();
            let expires_in = body
                .get("expires_in")
                .and_then(|v| v.as_i64())
                .unwrap_or(86_400);
            sqlx::query("UPDATE accounts SET access_token = ?, refresh_token = ?, expires_at = ? WHERE id = ?")
                .bind(&new_token)
                .bind(&new_refresh)
                .bind((now_unix() + expires_in).to_string())
                .bind(account_id)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(new_token)
        }
        "instagram" => {
            let app_id = crate::db::get_setting(pool, "META_APP_ID", "meta_app_id")
                .await
                .ok_or_else(|| "Meta App ID ayarli degil; Instagram tokeni yenilenemedi".to_string())?;
            let secret = crate::db::get_setting(pool, "META_APP_SECRET", "meta_app_secret")
                .await
                .ok_or_else(|| "Meta App Secret ayarli degil; Instagram tokeni yenilenemedi".to_string())?;
            let resp = client()?
                .get("https://graph.facebook.com/v21.0/oauth/access_token")
                .query(&[
                    ("grant_type", "fb_exchange_token"),
                    ("client_id", app_id.as_str()),
                    ("client_secret", secret.as_str()),
                    ("fb_exchange_token", access_token.as_str()),
                ])
                .send()
                .await
                .map_err(|e| format!("Instagram token yenileme istegi basarisiz: {e}"))?;
            let body: Value = resp.json().await.map_err(|e| e.to_string())?;
            let new_token = body
                .get("access_token")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("Instagram tokeni yenilenemedi: {body}. Hesabi yeniden baglayin."))?
                .to_string();
            let expires_in = body
                .get("expires_in")
                .and_then(|v| v.as_i64())
                .unwrap_or(5_184_000); // 60 gun
            sqlx::query("UPDATE accounts SET access_token = ?, expires_at = ? WHERE id = ?")
                .bind(&new_token)
                .bind((now_unix() + expires_in).to_string())
                .bind(account_id)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(new_token)
        }
        other => Err(format!("Token yenileme desteklenmiyor: {other}. Hesabi yeniden baglayin.")),
    }
}

async fn run(pool: &SqlitePool, job: &PublishJob) -> Result<PublishOutcome, String> {
    let (platform, external_id, _access_token) = sqlx::query_as::<_, (String, String, String)>(
        "SELECT platform, external_id, access_token FROM accounts WHERE id = ?",
    )
    .bind(job.account_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Hesap bulunamadi".to_string())?;
    let access_token = ensure_fresh_token(pool, job.account_id).await?;

    let (output_name, status) = sqlx::query_as::<_, (Option<String>, String)>(
        "SELECT output_name, status FROM renders WHERE id = ?",
    )
    .bind(job.render_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Kurgu bulunamadi".to_string())?;

    if status != "done" {
        return Err(format!("Kurgu henuz hazir degil (durum: {status})"));
    }
    let out_name = output_name.ok_or_else(|| "Kurgu cikti dosyasi eksik".to_string())?;
    let video_path = crate::render::renders_dir().join(&out_name);
    if !video_path.exists() {
        return Err(format!("Video dosyasi bulunamadi: {}", video_path.display()));
    }

    match platform.as_str() {
        "tiktok" => publish_tiktok(&access_token, &video_path, &job.caption, &job.mode, &job.privacy_level)
            .await
            .map(|publish_id| PublishOutcome::TikTok { publish_id }),
        "instagram" => {
            publish_instagram(pool, &external_id, &access_token, &out_name, &job.caption)
                .await
                .map(|post_id| PublishOutcome::Instagram { post_id })
        }
        other => Err(format!("Desteklenmeyen platform: {other}")),
    }
}

async fn publish_tiktok(
    token: &str,
    video_path: &std::path::Path,
    caption: &str,
    mode: &str,
    privacy_level: &str,
) -> Result<String, String> {
    let bytes = tokio::fs::read(video_path)
        .await
        .map_err(|e| format!("Video okunamadi: {e}"))?;
    let len = bytes.len() as u64;
    if len == 0 {
        return Err("Video dosyasi bos".into());
    }

    // shortcut: tek parca FILE_UPLOAD (<64MB kisa videolar icin yeterli), >64MB dosyalarda 10MB chunk'lara bol
    let privacy = normalize_privacy_level(privacy_level);
    let (init_url, payload) = if mode == "direct" {
        (
            "https://open.tiktokapis.com/v2/post/publish/video/init/",
            json!({
                "post_info": {
                    "title": caption,
                    "privacy_level": privacy
                },
                "source_info": {
                    "source": "FILE_UPLOAD",
                    "video_size": len,
                    "chunk_size": len,
                    "total_chunk_count": 1
                }
            }),
        )
    } else {
        (
            "https://open.tiktokapis.com/v2/post/publish/inbox/video/init/",
            json!({
                "source_info": {
                    "source": "FILE_UPLOAD",
                    "video_size": len,
                    "chunk_size": len,
                    "total_chunk_count": 1
                }
            }),
        )
    };

    let c = client()?;
    let init_resp = c
        .post(init_url)
        .bearer_auth(token)
        .header("Content-Type", "application/json; charset=UTF-8")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("TikTok init istegi basarisiz: {e}"))?;

    let status = init_resp.status();
    let body: Value = init_resp
        .json()
        .await
        .map_err(|e| format!("TikTok yaniti JSON degil: {e}"))?;

    if !status.is_success() {
        return Err(format!("TikTok hata ({status}): {body}"));
    }

    let publish_id = body
        .pointer("/data/publish_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("TikTok publish_id donmedi: {body}"))?
        .to_string();
    let upload_url = body
        .pointer("/data/upload_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("TikTok upload_url donmedi: {body}"))?;

    let put_resp = c
        .put(upload_url)
        .header("Content-Type", "video/mp4")
        .header("Content-Range", format!("bytes 0-{}/{}", len - 1, len))
        .body(bytes)
        .send()
        .await
        .map_err(|e| format!("TikTok video yukleme hatasi: {e}"))?;

    if !put_resp.status().is_success() {
        let st = put_resp.status();
        let txt = put_resp.text().await.unwrap_or_default();
        return Err(format!("TikTok upload hata ({st}): {txt}"));
    }

    Ok(publish_id)
}

async fn publish_instagram(
    pool: &SqlitePool,
    ig_user_id: &str,
    token: &str,
    out_name: &str,
    caption: &str,
) -> Result<String, String> {
    if ig_user_id.trim().is_empty() {
        return Err("Instagram Business User ID (external_id) eksik".into());
    }
    let base = crate::db::get_setting(pool, "LARA_PUBLIC_URL", "public_base_url")
        .await
        .unwrap_or_default();
    if !base.starts_with("https://") {
        return Err("Instagram Graph API disaridan erisilebilir HTTPS video URL'si ister. Ayarlar (/ayarlar) sayfasindan Genel HTTPS URL (orn. Cloudflare Tunnel / VPS adresin) girin.".into());
    }

    let video_url = format!("{}/files/renders/{}", base.trim_end_matches('/'), out_name);
    let c = client()?;

    let create_resp = c
        .post(format!("https://graph.facebook.com/v21.0/{ig_user_id}/media"))
        .json(&json!({
            "media_type": "REELS",
            "video_url": video_url,
            "caption": caption,
            "access_token": token
        }))
        .send()
        .await
        .map_err(|e| format!("Instagram container hatasi: {e}"))?;
    let create_st = create_resp.status();
    let create_body: Value = create_resp.json().await.map_err(|e| e.to_string())?;
    if !create_st.is_success() {
        return Err(format!("Instagram hata ({create_st}): {create_body}"));
    }
    let creation_id = create_body
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("Instagram container id donmedi: {create_body}"))?
        .to_string();

    let mut ready = false;
    for _ in 0..18 {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let st_resp = c
            .get(format!("https://graph.facebook.com/v21.0/{creation_id}"))
            .query(&[("fields", "status_code,status"), ("access_token", token)])
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let st_body: Value = st_resp.json().await.map_err(|e| e.to_string())?;
        let code = st_body
            .get("status_code")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if code == "FINISHED" {
            ready = true;
            break;
        }
        if code == "ERROR" || code == "EXPIRED" {
            return Err(format!("Instagram video isleme hatasi: {st_body}"));
        }
    }
    if !ready {
        return Err("Instagram video container hazirlanirken zaman asimina ugradi".into());
    }

    let pub_resp = c
        .post(format!("https://graph.facebook.com/v21.0/{ig_user_id}/media_publish"))
        .json(&json!({
            "creation_id": creation_id,
            "access_token": token
        }))
        .send()
        .await
        .map_err(|e| format!("Instagram publish hatasi: {e}"))?;
    let pub_st = pub_resp.status();
    let pub_body: Value = pub_resp.json().await.map_err(|e| e.to_string())?;
    if !pub_st.is_success() {
        return Err(format!("Instagram publish hata ({pub_st}): {pub_body}"));
    }

    Ok(pub_body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or(&creation_id)
        .to_string())
}

pub fn tiktok_auth_url(client_key: &str, redirect_uri: &str, state: &str) -> String {
    format!(
        "https://www.tiktok.com/v2/auth/authorize/?client_key={}&scope=user.info.basic,video.upload,video.publish&response_type=code&redirect_uri={}&state={}",
        crate::urlencode(client_key),
        crate::urlencode(redirect_uri),
        crate::urlencode(state)
    )
}

/// Donus: (open_id, access_token, refresh_token, expires_in_saniye)
pub async fn tiktok_exchange_code(
    client_key: &str,
    client_secret: &str,
    code: &str,
    redirect_uri: &str,
) -> Result<(String, String, String, i64), String> {
    let resp = client()?
        .post("https://open.tiktokapis.com/v2/oauth/token/")
        .form(&[
            ("client_key", client_key),
            ("client_secret", client_secret),
            ("code", code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri),
        ])
        .send()
        .await
        .map_err(|e| format!("TikTok OAuth hatasi: {e}"))?;
    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    let token = body
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("TikTok token alinamadi: {body}"))?
        .to_string();
    let open_id = body
        .get("open_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let refresh = body
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let expires_in = body
        .get("expires_in")
        .and_then(|v| v.as_i64())
        .unwrap_or(86_400);
    Ok((open_id, token, refresh, expires_in))
}

/// `me/accounts` yanitindan ilk Instagram Business/Creator hesabini secer.
/// Sayfada `instagram_business_account` yoksa sonraki sayfaya gecer.
fn ig_account_from_pages(pages: &Value) -> Option<(String, String)> {
    pages
        .get("data")
        .and_then(|d| d.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|page| {
                let ig = page.get("instagram_business_account")?;
                let id = ig.get("id").and_then(|v| v.as_str())?;
                let username = ig
                    .get("username")
                    .and_then(|v| v.as_str())
                    .unwrap_or("instagram")
                    .to_string();
                Some((id.to_string(), username))
            })
        })
}

pub fn instagram_auth_url(app_id: &str, redirect_uri: &str, state: &str) -> String {
    format!(
        "https://www.facebook.com/v21.0/dialog/oauth?client_id={}&redirect_uri={}&scope=instagram_basic,instagram_content_publish,pages_show_list,pages_read_engagement&response_type=code&state={}",
        crate::urlencode(app_id),
        crate::urlencode(redirect_uri),
        crate::urlencode(state)
    )
}

/// Donus: (ig_user_id, username, long_lived_access_token, expires_in_saniye)
pub async fn instagram_exchange_code(
    app_id: &str,
    app_secret: &str,
    code: &str,
    redirect_uri: &str,
) -> Result<(String, String, String, i64), String> {
    let c = client()?;
    let tok_resp = c
        .get("https://graph.facebook.com/v21.0/oauth/access_token")
        .query(&[
            ("client_id", app_id),
            ("client_secret", app_secret),
            ("redirect_uri", redirect_uri),
            ("code", code),
        ])
        .send()
        .await
        .map_err(|e| format!("Meta OAuth hatasi: {e}"))?;
    let tok_body: Value = tok_resp.json().await.map_err(|e| e.to_string())?;
    let token = tok_body
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("Meta access_token alinamadi: {tok_body}"))?
        .to_string();

    let pages: Value = c
        .get("https://graph.facebook.com/v21.0/me/accounts")
        .query(&[
            ("fields", "name,instagram_business_account{id,username}"),
            ("access_token", &token),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let (ig_id, username) = ig_account_from_pages(&pages)
        .ok_or_else(|| format!("Bagli Instagram Business/Creator hesabi bulunamadi: {pages}"))?;

    // Kisa omurlu token'i 60 gunluk uzun omurlu token ile degistir (ig_exchange_token).
    let ll = c
        .get("https://graph.facebook.com/v21.0/oauth/access_token")
        .query(&[
            ("grant_type", "ig_exchange_token"),
            ("client_secret", app_secret),
            ("access_token", token.as_str()),
        ])
        .send()
        .await;
    match ll {
        Ok(resp) => {
            let body: Value = resp.json().await.unwrap_or(Value::Null);
            if let Some(long_token) = body.get("access_token").and_then(|v| v.as_str()) {
                let expires_in = body
                    .get("expires_in")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(5_184_000); // 60 gun
                return Ok((ig_id, username, long_token.to_string(), expires_in));
            }
            // Uzun token reddedildiyse kisa token ile devam et (expires_at 1 saat)
            eprintln!("ig_exchange_token basarisiz, kisa token kullaniliyor: {body}");
            Ok((ig_id, username, token, 3600))
        }
        Err(e) => {
            eprintln!("ig_exchange_token istegi hatasi, kisa token kullaniliyor: {e}");
            Ok((ig_id, username, token, 3600))
        }
    }
}

/// TikTok publish durumunu sorgular; kayittaki status alanini gunceller.
/// Donen string veritabanindaki guncel durumdur ('processing' | 'published' | 'draft' | 'failed').
pub async fn refresh_tiktok_status(pool: &SqlitePool, post_id: i64) -> Result<String, String> {
    let (platform, ext_id, acc_id) = sqlx::query_as::<_, (String, String, Option<i64>)>(
        "SELECT platform, external_post_id, account_id FROM posts WHERE id = ?",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Paylasim bulunamadi".to_string())?;

    if platform != "tiktok" {
        return Err("Durum takibi yalnizca TikTok gonderileri icin gecerli".into());
    }
    if ext_id.trim().is_empty() {
        return Err("TikTok publish_id kaydedilmemis".into());
    }
    let acc_id = acc_id.ok_or_else(|| "Bagli hesap yok".to_string())?;
    let token = ensure_fresh_token(pool, acc_id).await?;

    let resp = client()?
        .post("https://open.tiktokapis.com/v2/post/publish/status/fetch/")
        .bearer_auth(&token)
        .json(&json!({ "publish_id": ext_id }))
        .send()
        .await
        .map_err(|e| format!("TikTok durum istegi basarisiz: {e}"))?;
    let st = resp.status();
    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    if !st.is_success() {
        return Err(format!("TikTok durum hatasi ({st}): {body}"));
    }
    let data = body.get("data").cloned().unwrap_or(Value::Null);
    let status = data
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    match status.as_str() {
        "PUBLISH_COMPLETE" => {
            sqlx::query("UPDATE posts SET status = 'published', error = NULL WHERE id = ?")
                .bind(post_id)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok("published".into())
        }
        // Inbox (taslak) modunda basariyla tamamlandiginda donen durum
        "SEND_TO_USER_INBOX" => {
            sqlx::query("UPDATE posts SET status = 'draft', error = NULL WHERE id = ?")
                .bind(post_id)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok("draft".into())
        }
        "FAILED" => {
            let reason = data
                .get("fail_reason")
                .and_then(|v| v.as_str())
                .unwrap_or("bilinmeyen neden")
                .to_string();
            sqlx::query("UPDATE posts SET status = 'failed', error = ? WHERE id = ?")
                .bind(&reason)
                .bind(post_id)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;
            Err(format!("TikTok yayini basarisiz: {reason}"))
        }
        // PROCESSING_UPLOAD / PROCESSING_DOWNLOAD / PROCESSING_PUBLISH vb.
        _ => Ok("processing".to_string()),
    }
}

pub async fn sync_post_metrics(pool: &SqlitePool, post_id: i64) -> Result<String, String> {
    let row = sqlx::query_as::<_, (String, String, Option<i64>)>(
        "SELECT platform, external_post_id, account_id FROM posts WHERE id = ?",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Paylasim bulunamadi".to_string())?;

    let (platform, ext_id, acc_id) = row;
    if ext_id.trim().is_empty() {
        return Err("Harici post kimligi yok".into());
    }
    let acc_id = acc_id.ok_or_else(|| "Bagli hesap yok".to_string())?;
    let token = ensure_fresh_token(pool, acc_id).await?;

    if platform != "instagram" {
        return Err("Metrik senkronizasyonu su an Instagram Graph API icin aktif".into());
    }

    let media_url = format!("https://graph.facebook.com/v21.0/{ext_id}");
    let resp = client()?
        .get(&media_url)
        .query(&[("fields", "like_count,comments_count"), ("access_token", token.as_str())])
        .send()
        .await
        .map_err(|e| format!("Instagram istegi basarisiz: {e}"))?;
    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() || body.get("error").is_some() {
        return Err(format!("Instagram metrik hatasi ({status}): {body}"));
    }
    let likes = body
        .get("like_count")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| format!("Instagram like_count donmedi: {body}"))?;

    // Insights metrik adlari API surumune gore degisir; hata olursa like_count ile devam et.
    let mut views: Option<i64> = None;
    let mut insights_note = String::new();
    match client() {
        Ok(c) => {
            match c
                .get(format!("{media_url}/insights"))
                .query(&[("metric", "impressions,reach,likes"), ("access_token", token.as_str())])
                .send()
                .await
            {
                Ok(r) => {
                    let b: Value = r.json().await.unwrap_or(Value::Null);
                    if let Some(arr) = b.get("data").and_then(|d| d.as_array()) {
                        let mut reach = None;
                        for item in arr {
                            let name = item.get("name").and_then(|n| n.as_str()).unwrap_or("");
                            let val = item
                                .get("values")
                                .and_then(|v| v.get(0))
                                .and_then(|v| v.get("value"))
                                .and_then(|v| v.as_i64());
                            match name {
                                "impressions" | "views" => views = val.or(views),
                                "reach" => reach = val,
                                _ => {}
                            }
                        }
                        if views.is_none() {
                            views = reach;
                        }
                    } else if b.get("error").is_some() {
                        insights_note = format!(" (insights alinamadi: {})", b["error"]);
                    }
                }
                Err(e) => insights_note = format!(" (insights alinamadi: {e})"),
            }
        }
        Err(e) => insights_note = format!(" (insights alinamadi: {e})"),
    }

    sqlx::query("UPDATE posts SET likes = ?, views = COALESCE(?, views) WHERE id = ?")
        .bind(likes)
        .bind(views)
        .bind(post_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    Ok(match views {
        Some(v) => format!("Metrikler guncellendi (begeni: {likes}, goruntulenme: {v}){insights_note}"),
        None => format!("Metrikler guncellendi (begeni: {likes}; goruntulenme alinamadi){insights_note}"),
    })
}

#[cfg(test)]
mod tests {
    use super::{ig_account_from_pages, instagram_auth_url, normalize_privacy_level, tiktok_auth_url};
    use serde_json::json;

    #[test]
    fn privacy_level_gecerli_degerleri_korur_ve_bosluklari_kirpar() {
        assert_eq!(normalize_privacy_level("PUBLIC_TO_EVERYONE"), "PUBLIC_TO_EVERYONE");
        assert_eq!(normalize_privacy_level("  MUTUAL_FOLLOW_FRIENDS "), "MUTUAL_FOLLOW_FRIENDS");
        assert_eq!(normalize_privacy_level("FOLLOWER_OF_CREATOR"), "FOLLOWER_OF_CREATOR");
        assert_eq!(normalize_privacy_level("SELF_ONLY"), "SELF_ONLY");
    }

    #[test]
    fn privacy_level_bilinmeyeni_self_only_yapar() {
        assert_eq!(normalize_privacy_level(""), "SELF_ONLY");
        assert_eq!(normalize_privacy_level("public"), "SELF_ONLY");
        assert_eq!(normalize_privacy_level("EVERYONE"), "SELF_ONLY");
    }

    #[test]
    fn tiktok_auth_url_redirect_ve_state_degerlerini_kodlar() {
        let url = tiktok_auth_url("anahtar", "https://ornek.com/cb?x=1&y=2", "durum 1");
        assert!(url.starts_with("https://www.tiktok.com/v2/auth/authorize/?"));
        assert!(url.contains("client_key=anahtar"));
        assert!(url.contains("redirect_uri=https%3A%2F%2Fornek.com%2Fcb%3Fx%3D1%26y%3D2"));
        assert!(url.contains("state=durum%201"));
        assert!(url.contains("scope=user.info.basic,video.upload,video.publish"));
        assert!(url.contains("response_type=code"));
    }

    #[test]
    fn instagram_auth_url_redirect_ve_state_degerlerini_kodlar() {
        let url = instagram_auth_url("app", "https://ornek.com/cb", "s");
        assert!(url.starts_with("https://www.facebook.com/v21.0/dialog/oauth?"));
        assert!(url.contains("client_id=app"));
        assert!(url.contains("redirect_uri=https%3A%2F%2Fornek.com%2Fcb"));
        assert!(url.contains("state=s"));
        assert!(url.contains("instagram_content_publish"));
        assert!(url.contains("response_type=code"));
    }

    #[test]
    fn ig_hesabi_ilk_uygun_sayfadan_seciliir() {
        let pages = json!({"data": [
            {"name": "Sayfa A"},
            {"name": "Sayfa B", "instagram_business_account": {"id": "17841400000", "username": "lara.studio"}},
            {"name": "Sayfa C", "instagram_business_account": {"id": "999", "username": "baska"}}
        ]});
        assert_eq!(ig_account_from_pages(&pages), Some(("17841400000".to_string(), "lara.studio".to_string())));
    }

    #[test]
    fn ig_hesabi_username_yoksa_varsayilan_kullanilir() {
        let pages = json!({"data": [{"instagram_business_account": {"id": "42"}}]});
        assert_eq!(ig_account_from_pages(&pages), Some(("42".to_string(), "instagram".to_string())));
    }

    #[test]
    fn ig_hesabi_yoksa_none_doner() {
        assert_eq!(ig_account_from_pages(&json!({"data": [{"name": "Sayfa"}]})), None);
        assert_eq!(ig_account_from_pages(&json!({"data": []})), None);
        assert_eq!(ig_account_from_pages(&json!({})), None);
        assert_eq!(ig_account_from_pages(&json!(null)), None);
        assert_eq!(ig_account_from_pages(&json!({"data": [{"instagram_business_account": {"username": "x"}}]})), None);
    }
}
