//! Meta Reklam Kütüphanesi sayfası: arama formu, sonuç kartları, koleksiyona kaydetme.

use crate::{ads, ui, urlencode, AppState};
use axum::{
    extract::{Query, State},
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct AdsQuery {
    pub q: Option<String>,
    pub country: Option<String>,
    pub msg: Option<String>,
}

pub async fn reklamlar_page(State(st): State<AppState>, Query(q): Query<AdsQuery>) -> Response {
    let token = ads::access_token(&st.pool).await;
    let query = q.q.as_deref().unwrap_or("").trim().to_string();
    let country = q
        .country
        .as_deref()
        .map(str::trim)
        .filter(|c| matches!(*c, "TR" | "US" | "DE" | "GB" | "FR" | "NL" | "AE" | "RU"))
        .unwrap_or("TR")
        .to_string();

    let msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();

    // Kayıtlı reklamlar (koleksiyondan) — payload'daki Meta id'leri.
    let saved_ids: std::collections::HashSet<String> =
        sqlx::query_scalar::<_, String>("SELECT payload FROM saved_items WHERE kind = 'reklam'")
            .fetch_all(&st.pool)
            .await
            .unwrap_or_default()
            .iter()
            .filter_map(|p| {
                serde_json::from_str::<serde_json::Value>(p)
                    .ok()?
                    .get("ad_id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            })
            .collect();

    let setup = r#"<div class="card"><h2>Meta Reklam Kütüphanesi kurulumu</h2>
<p class="muted">Rakip reklamlarını aramak için Meta Graph API <strong>ads_read</strong> yetkili bir erişim token'ı gerekir.</p>
<ol style="color:var(--muted);line-height:1.8">
<li><a href="https://business.facebook.com/settings/" target="_blank" rel="noopener">Meta Business Settings</a> → Sistem Kullanıcıları → token oluştur (ads_read yetkisi).</li>
<li>Token'ı <a href="/ayarlar">Ayarlar</a> sayfasındaki <strong>META_ACCESS_TOKEN</strong> alanına yapıştır (ya da META_ACCESS_TOKEN ortam değişkenini tanımla).</li>
</ol>
<div class="row"><a class="btn" href="/ayarlar">Ayarlara Git</a></div></div>"#;

    let results_html = if query.is_empty() {
        if token.is_none() {
            setup.to_string()
        } else {
            String::new()
        }
    } else if token.is_none() {
        setup.to_string()
    } else {
        match ads::search_ads(&st.pool, &query, &country, true, 24).await {
            Ok(list) if list.is_empty() => r#"<div class="card"><p class="muted">Sonuç yok. Farklı bir anahtar kelime veya marka adı dene.</p></div>"#.to_string(),
            Ok(list) => {
                let cards: String = list
                    .iter()
                    .map(|ad| {
                        let is_saved = saved_ids.contains(&ad.id);
                        let save = if is_saved {
                            r#"<span class="tag done">Koleksiyonda</span>"#.to_string()
                        } else {
                            format!(
                                r#"<form method="post" action="/kaydet" style="display:inline"><input type="hidden" name="kind" value="reklam"><input type="hidden" name="back" value="/reklamlar?q={q}"><input type="hidden" name="title" value="{title}"><input type="hidden" name="url" value="{url}"><input type="hidden" name="note" value="{page}"><input type="hidden" name="ad_id" value="{ad_id}"><button class="btn btn-ghost" type="submit" style="padding:3px 10px;font-size:.76rem">Kaydet</button></form>"#,
                                q = urlencode(&query),
                                title = ui::esc(&ad.title),
                                url = ui::esc(&ad.snapshot_url),
                                page = ui::esc(&ad.page_name),
                                ad_id = ui::esc(&ad.id)
                            )
                        };
                        let platforms = if ad.platforms.is_empty() {
                            String::new()
                        } else {
                            format!(
                                " <span class=\"muted\">{}</span>",
                                ui::esc(&ad.platforms.join(", "))
                            )
                        };
                        let snap = if ad.snapshot_url.is_empty() {
                            String::new()
                        } else {
                            format!(
                                r#" <a href="{}" target="_blank" rel="noopener">Reklamı Gör</a>"#,
                                ui::esc(&ad.snapshot_url)
                            )
                        };
                        format!(
                            r#"<div class="card"><div style="display:flex;justify-content:space-between;gap:10px;flex-wrap:wrap">
<div style="min-width:0"><strong>{title}</strong>{platforms}<br><span class="muted">{page} · {date}</span></div><div>{save}</div></div>
<p style="margin-top:10px;white-space:pre-wrap">{body}</p>
<div class="row" style="margin-top:6px">{snap}</div></div>"#,
                            title = ui::esc(if ad.title.is_empty() { "(başlıksız)" } else { &ad.title }),
                            platforms = platforms,
                            page = ui::esc(&ad.page_name),
                            date = ui::esc(&ad.start_date),
                            save = save,
                            body = ui::esc(if ad.body.is_empty() { "(metin yok)" } else { &ad.body }),
                            snap = snap
                        )
                    })
                    .collect();
                format!(
                    r#"<div class="card"><h2>{n} reklam bulundu</h2><p class="muted">"{q}" · Meta Ad Library (aktif reklamlar, {country})</p></div>{cards}"#,
                    n = list.len(),
                    q = ui::esc(&query),
                    country = ui::esc(&country),
                    cards = cards
                )
            }
            Err(e) => format!(
                r#"<div class="err-box">{}</div>"#,
                ui::esc(&e)
            ),
        }
    };

    let country_opts: String = [
        ("TR", "Türkiye"),
        ("US", "ABD"),
        ("DE", "Almanya"),
        ("GB", "İngiltere"),
        ("FR", "Fransa"),
        ("NL", "Hollanda"),
        ("AE", "BAE"),
    ]
    .iter()
    .map(|(code, label)| {
        let sel = if country == *code { " selected" } else { "" };
        format!(r#"<option value="{code}"{sel}>{label}</option>"#)
    })
    .collect();

    let body = format!(
        r#"{msg}<h1>Reklam Kütüphanesi</h1><p class="muted">Rakiplerinin aktif Meta (Facebook/Instagram) reklamlarını ara — başlık, metin ve yaratıcı mesajları gör.</p>
<div class="card">
<form method="get" class="row" style="margin-top:0">
<input name="q" value="{q}" placeholder="Marka, rakip veya anahtar kelime..." style="flex:1" required>
<select name="country">{country_opts}</select>
<button class="btn" type="submit">Ara</button>
</form>
</div>
{results}"#,
        msg = msg,
        q = ui::esc(&query),
        country_opts = country_opts,
        results = results_html
    );
    Html(ui::page("Reklam Kütüphanesi", &body)).into_response()
}
