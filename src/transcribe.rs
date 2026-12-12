use serde_json::Value;
use sqlx::SqlitePool;
use std::path::Path;
use tokio::process::Command;

pub async fn transcribe_media_file(pool: &SqlitePool, media_path: &Path) -> Result<String, String> {
    transcribe_inner(pool, media_path, false).await
}

pub async fn transcribe_media_timestamped(
    pool: &SqlitePool,
    media_path: &Path,
) -> Result<String, String> {
    transcribe_inner(pool, media_path, true).await
}

async fn transcribe_inner(
    pool: &SqlitePool,
    media_path: &Path,
    timestamped: bool,
) -> Result<String, String> {
    if !media_path.exists() {
        return Err(format!("Dosya bulunamadi: {}", media_path.display()));
    }

    let (endpoint, model, key) = if let Some(k) =
        crate::db::get_setting(pool, "GROQ_API_KEY", "groq_api_key").await
    {
        (
            "https://api.groq.com/openai/v1/audio/transcriptions",
            "whisper-large-v3-turbo",
            k,
        )
    } else if let Some(k) = crate::db::get_setting(pool, "OPENAI_API_KEY", "openai_api_key").await
    {
        (
            "https://api.openai.com/v1/audio/transcriptions",
            "whisper-1",
            k,
        )
    } else {
        return Err(
            "Whisper transkript icin Ayarlar (/ayarlar) sayfasindan Groq veya OpenAI API anahtari ekleyin."
                .into(),
        );
    };

    let tmp_dir = crate::render::data_dir().join("tmp");
    let _ = tokio::fs::create_dir_all(&tmp_dir).await;
    let tmp_mp3 = tmp_dir.join(format!("whisper_{}.mp3", uuid::Uuid::new_v4()));

    let ff = Command::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(media_path)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-b:a", "32k"])
        .arg(&tmp_mp3)
        .output()
        .await
        .map_err(|e| format!("ffmpeg ses ayiklama hatasi: {e}"))?;

    if !ff.status.success() {
        let _ = tokio::fs::remove_file(&tmp_mp3).await;
        return Err("Videodan ses ayiklanamadi (ses kanali olmayabilir).".into());
    }

    let audio_bytes = tokio::fs::read(&tmp_mp3)
        .await
        .map_err(|e| format!("Ses dosyasi okunamadi: {e}"))?;
    let _ = tokio::fs::remove_file(&tmp_mp3).await;

    let boundary = format!("----LaraBoundary{}", uuid::Uuid::new_v4().simple());
    let fmt = if timestamped { "verbose_json" } else { "json" };
    let body = build_multipart_audio_with_format(
        &boundary,
        "audio.mp3",
        &audio_bytes,
        model,
        "tr",
        fmt,
    );

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post(endpoint)
        .bearer_auth(key)
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Whisper API istegi basarisiz: {e}"))?;

    let status = resp.status();
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("Whisper yaniti JSON degil: {e}"))?;

    if !status.is_success() {
        return Err(format!("Whisper hata ({status}): {json}"));
    }

    if timestamped
        && let Some(segs) = json.get("segments").and_then(|v| v.as_array())
    {
            let lines: Vec<String> = segs
                .iter()
                .filter_map(|s| {
                    let st = s.get("start").and_then(|x| x.as_f64())? as u64;
                    let en = s.get("end").and_then(|x| x.as_f64())? as u64;
                    let txt = s.get("text").and_then(|x| x.as_str())?.trim();
                    if txt.is_empty() {
                        return None;
                    }
                    Some(format!(
                        "[{:02}:{:02} - {:02}:{:02}] {txt}",
                        st / 60,
                        st % 60,
                        en / 60,
                        en % 60
                    ))
                })
                .collect();
            if !lines.is_empty() {
                return Ok(lines.join("\n"));
            }
    }

    json.get("text")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Konusma metni bos dondu".into())
}

pub fn build_multipart_audio_with_format(
    boundary: &str,
    filename: &str,
    audio_bytes: &[u8],
    model: &str,
    language: &str,
    response_format: &str,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(audio_bytes.len() + 512);
    for (name, val) in [
        ("model", model),
        ("language", language),
        ("response_format", response_format),
    ] {
        if val.is_empty() {
            continue;
        }
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n"
            )
            .as_bytes(),
        );
    }
    out.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: audio/mpeg\r\n\r\n"
        )
        .as_bytes(),
    );
    out.extend_from_slice(audio_bytes);
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}
