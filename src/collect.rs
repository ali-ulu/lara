use serde_json::Value;
use sqlx::SqlitePool;

const SEARCH_URL: &str = "https://api.scrapegraphai.com/v1/searchscraper";

#[derive(Debug, Default, Clone)]
pub struct NewVideo {
    pub platform: String,
    pub url: String,
    pub title: String,
    pub author: String,
    pub views: Option<i64>,
    pub likes: Option<i64>,
    pub author_avg_views: Option<i64>,
    pub hook: String,
    pub format: String,
    pub niche: String,
    pub source: String,
}

async fn post_prompt(pool: &SqlitePool, prompt: &str) -> Result<Value, String> {
    let key = crate::db::get_setting(pool, "SCRAPEGRAPH_API_KEY", "scrapegraph_api_key")
        .await
        .ok_or_else(|| {
            "SCRAPEGRAPH_API_KEY tanimli degil. Ayarlar sayfasindan (/ayarlar) kaydedebilir veya `SCRAPEGRAPH_API_KEY` ortam degiskenini ayarlayabilirsiniz.".to_string()
        })?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post(SEARCH_URL)
        .header("api-key", key)
        .json(&serde_json::json!({ "user_prompt": prompt }))
        .send()
        .await
        .map_err(|e| format!("ScrapeGraphAI istegi basarisiz: {e}"))?;

    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("ScrapeGraphAI yaniti JSON degil: {e}"))?;

    if !status.is_success() {
        return Err(format!("ScrapeGraphAI hata ({status}): {body}"));
    }

    Ok(body.get("result").cloned().unwrap_or(Value::Null))
}

/// ScrapeGraphAI SearchScraper ile viral video arar.
pub async fn search_viral(pool: &SqlitePool, query: &str, niche: &str) -> Result<Vec<NewVideo>, String> {
    let prompt = format!(
        "TikTok ve Instagram Reels'te son 30 gunde viral olmus (100.000+ izlenme) {niche} nisindeki videolari listele. \
         Konu: {query}. Her video icin su alanlari iceren bir JSON dizisi don, baska metin yazma: \
         [{{\"url\":\"...\",\"title\":\"...\",\"author\":\"...\",\"views\":0,\"likes\":0,\"author_avg_views\":0,\"hook\":\"videonun ilk 3 saniyedeki aciklama\",\"format\":\"format adi (orn. talking-head, liste, before-after)\",\"platform\":\"tiktok|instagram\"}}]",
        niche = if niche.is_empty() { "genel" } else { niche },
        query = query
    );
    let result = post_prompt(pool, &prompt).await?;
    parse_videos(result, niche, "scrapegraph")
}

/// Rakip hesaptaki yuksek izlenmeli (outlier) videolari tarar.
pub async fn check_competitor(
    pool: &SqlitePool,
    platform: &str,
    handle: &str,
    min_views: i64,
    niche: &str,
) -> Result<Vec<NewVideo>, String> {
    let clean_handle = handle.trim().trim_start_matches('@');
    let prompt = format!(
        "{platform} uzerindeki @{clean_handle} hesabinin son donemde {min_views}+ izlenmeyi gecen viral videolarini bul. \
         Sadece su alanlari iceren bir JSON dizisi don, baska metin yazma: \
         [{{\"url\":\"...\",\"title\":\"...\",\"author\":\"@{clean_handle}\",\"views\":0,\"likes\":0,\"author_avg_views\":0,\"hook\":\"ilk 3 saniye kancasi\",\"format\":\"format adi\",\"platform\":\"{platform}\"}}]"
    );
    let result = post_prompt(pool, &prompt).await?;
    parse_videos(result, niche, &format!("spy:@{clean_handle}"))
}

/// Herkese acik TikTok / Instagram Reels baglantisindan konusma metni ve ozet cikarir.
pub async fn fetch_url_transcript(pool: &SqlitePool, url: &str) -> Result<String, String> {
    let prompt = format!(
        "Su kisa videonun ({url}) konusma transkriptini (zaman damgalariyla), ekranda yazan metinleri ve ilk 3 saniyedeki kancasini Turkce duz metin olarak cikar."
    );
    let result = post_prompt(pool, &prompt).await?;
    match result {
        Value::String(s) if !s.trim().is_empty() => Ok(s),
        other => Ok(serde_json::to_string_pretty(&other).unwrap_or_else(|_| other.to_string())),
    }
}

fn parse_videos(result: Value, niche: &str, source: &str) -> Result<Vec<NewVideo>, String> {
    let array_value: Option<Value> = match &result {
        Value::Array(_) => Some(result.clone()),
        Value::Object(map) => map
            .values()
            .find(|v| v.is_array())
            .cloned()
            .or_else(|| Some(result.clone())),
        Value::String(s) => extract_json_array(s),
        _ => None,
    };

    let arr = match array_value {
        Some(Value::Array(a)) => a,
        _ => {
            return Err(format!(
                "Beklenen video listesi ayristiralamadi. Ham sonuc: {}",
                truncate_str(&result.to_string(), 500)
            ))
        }
    };

    let mut out = Vec::new();
    for item in arr {
        let url = item.get("url").and_then(as_str).unwrap_or_default();
        if url.is_empty() {
            continue;
        }
        out.push(NewVideo {
            platform: item
                .get("platform")
                .and_then(as_str)
                .unwrap_or_else(|| detect_platform(&url).to_string()),
            url,
            title: item.get("title").and_then(as_str).unwrap_or_default(),
            author: item.get("author").and_then(as_str).unwrap_or_default(),
            views: item.get("views").and_then(as_i64),
            likes: item.get("likes").and_then(as_i64),
            author_avg_views: item.get("author_avg_views").and_then(as_i64),
            hook: item.get("hook").and_then(as_str).unwrap_or_default(),
            format: item.get("format").and_then(as_str).unwrap_or_default(),
            niche: niche.to_string(),
            source: source.to_string(),
        });
    }
    Ok(out)
}

fn extract_json_array(s: &str) -> Option<Value> {
    let start = s.find('[')?;
    let end = s.rfind(']')?;
    serde_json::from_str(&s[start..=end]).ok()
}

fn as_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => parse_view_count(s),
        _ => None,
    }
}

/// "1.2M", "100K", "1,5 Mn", "1.234.567" gibi izlenme/begeni sayilarini sayiya cevirir.
/// Desteklenen son ekler: k/bin (1e3), m/mn/milyon (1e6), b/bn/milyar (1e9).
pub fn parse_view_count(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let mut split = 0;
    for (i, c) in s.char_indices() {
        if c.is_ascii_digit() || c == '.' || c == ',' || c == ' ' {
            split = i + c.len_utf8();
        } else {
            break;
        }
    }
    let (num_part, suffix) = s.split_at(split);
    // "1,5 Mn goruntulenme" gibi durumlarda sadece ilk kelimeyi ek say
    let suffix = suffix
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| c == '.')
        .to_lowercase();
    let multiplier: f64 = match suffix.as_str() {
        "" => 1.0,
        "k" | "bin" => 1e3,
        "m" | "mn" | "milyon" => 1e6,
        "b" | "bn" | "mlr" | "milyar" => 1e9,
        _ => return None,
    };
    let cleaned: String = num_part
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let normalized = normalize_number(&cleaned, !suffix.is_empty())?;
    let value: f64 = normalized.parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some((value * multiplier).round() as i64)
}

fn normalize_number(s: &str, has_suffix: bool) -> Option<String> {
    match (s.contains('.'), s.contains(',')) {
        (true, true) => {
            // Son ayrac ondalik, digeri binlik ayraci: "1.234.567,5" / "1,234,567.5"
            let last_dot = s.rfind('.').unwrap();
            let last_comma = s.rfind(',').unwrap();
            if last_comma > last_dot {
                Some(s.replace('.', "").replace(',', "."))
            } else {
                Some(s.replace(',', ""))
            }
        }
        (false, true) => {
            let parts: Vec<&str> = s.split(',').collect();
            if parts.len() == 2 && parts[1].len() != 3 {
                // tek virgul ve 1-2 hane: ondalik virgul ("1,5")
                Some(s.replace(',', "."))
            } else {
                // binlik ayraci ("1,234,567")
                Some(s.replace(',', ""))
            }
        }
        (true, false) => {
            let parts: Vec<&str> = s.split('.').collect();
            let all_groups_of_three = !parts[0].is_empty()
                && parts[0].len() <= 3
                && parts[1..].iter().all(|p| p.len() == 3);
            if parts.len() > 2 {
                // "1.234.567" -> binlik ayrac
                return if all_groups_of_three {
                    Some(s.replace('.', ""))
                } else {
                    None
                };
            }
            // tek nokta: suffix varsa ondalik ("1.2M"), yoksa 3 haneli grup ise binlik
            if has_suffix {
                Some(s.to_string())
            } else if all_groups_of_three {
                Some(s.replace('.', ""))
            } else {
                Some(s.to_string())
            }
        }
        (false, false) => Some(s.to_string()),
    }
}

fn detect_platform(url: &str) -> &'static str {
    if url.contains("tiktok") {
        "tiktok"
    } else if url.contains("instagram") {
        "instagram"
    } else {
        "diger"
    }
}

fn truncate_str(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        detect_platform, extract_json_array, parse_videos, parse_view_count, truncate_str,
    };
    use serde_json::json;

    #[test]
    fn parses_suffixes() {
        assert_eq!(parse_view_count("1.2M"), Some(1_200_000));
        assert_eq!(parse_view_count("100K"), Some(100_000));
        assert_eq!(parse_view_count("1,5 Mn"), Some(1_500_000));
        assert_eq!(parse_view_count("2B"), Some(2_000_000_000));
        assert_eq!(parse_view_count("750 bin"), Some(750_000));
        assert_eq!(parse_view_count("1234567"), Some(1_234_567));
        assert_eq!(parse_view_count("1.234.567"), Some(1_234_567));
        assert_eq!(parse_view_count("2,5"), Some(3)); // 2.5 yuvarlanir
        assert_eq!(parse_view_count(""), None);
        assert_eq!(parse_view_count("abc"), None);
    }

    #[test]
    fn platform_url_ile_eslesir() {
        assert_eq!(detect_platform("https://www.tiktok.com/@a/video/1"), "tiktok");
        assert_eq!(detect_platform("https://instagram.com/reel/1"), "instagram");
        assert_eq!(detect_platform("https://youtube.com/shorts/1"), "diger");
    }

    #[test]
    fn truncate_str_karakter_sayar_ve_ek_koyar() {
        assert_eq!(truncate_str("kisa", 10), "kisa");
        assert_eq!(truncate_str("şğüöçı", 3), "şğü…");
        assert_eq!(truncate_str("abc", 3), "abc");
    }

    #[test]
    fn extract_json_array_metin_icinden_dizi_alir() {
        assert_eq!(
            extract_json_array("cevap: [{\"a\":1}] son"),
            Some(json!([{"a": 1}]))
        );
        assert!(extract_json_array("dizi yok").is_none());
        assert!(extract_json_array("[bozuk").is_none());
    }

    #[test]
    fn parse_videos_urlsuz_kayitlari_atlar_ve_alanlari_doldurur() {
        let result = json!([
            {"url": "https://www.tiktok.com/@a/video/1", "title": "T", "views": "1.2K", "likes": 5},
            {"title": "url yok"}
        ]);
        let vids = parse_videos(result, "kahve", "test").unwrap();
        assert_eq!(vids.len(), 1);
        assert_eq!(vids[0].platform, "tiktok");
        assert_eq!(vids[0].views, Some(1200));
        assert_eq!(vids[0].likes, Some(5));
        assert_eq!(vids[0].niche, "kahve");
        assert_eq!(vids[0].source, "test");
    }

    #[test]
    fn parse_videos_metin_icindeki_diziyi_de_ayristirir() {
        let vids = parse_videos(
            json!("İşte liste: [{\"url\":\"https://instagram.com/reel/1\"}]"),
            "",
            "x",
        )
        .unwrap();
        assert_eq!(vids.len(), 1);
        assert_eq!(vids[0].platform, "instagram");
    }

    #[test]
    fn parse_videos_dizi_yoksa_hata_doner() {
        assert!(parse_videos(json!({"a": 1}), "", "x").is_err());
    }
}
