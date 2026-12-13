//! Carousel Stüdyosu sayfaları: galeri + oluşturma, detay/düzenleme, PNG render, ZIP indirme.

use crate::{carousel, llm, ui, urlencode, AppState};
use axum::{
    extract::{Form, Path, Query, State},
    http::header,
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Cq {
    pub msg: Option<String>,
}

fn msg_html(msg: &Option<String>) -> String {
    msg.as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default()
}

fn find_tpl(id: &str) -> Option<&'static carousel::Template> {
    carousel::TEMPLATES.iter().find(|t| t.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msg_html_mesaj_yoksa_bos_doner() {
        assert_eq!(msg_html(&None), "");
    }

    #[test]
    fn msg_html_mesaji_kacar() {
        assert_eq!(msg_html(&Some("Kaydedildi".into())), r#"<div class="msg">Kaydedildi</div>"#);
        let html = msg_html(&Some("<script>alert('x')</script>".into()));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("&#39;"));
    }

    #[test]
    fn find_tpl_tum_sablonlari_bulur() {
        for tpl in carousel::TEMPLATES {
            let found = find_tpl(tpl.id).expect("sablon bulunamadi");
            assert_eq!(found.id, tpl.id);
            assert_eq!(found.name, tpl.name);
        }
    }

    #[test]
    fn find_tpl_bilinmeyen_kimlikte_none_doner() {
        assert!(find_tpl("").is_none());
        assert!(find_tpl("editorial ").is_none());
        assert!(find_tpl("yok-boyle-bir-sablon").is_none());
    }
}

// ---------- Liste / galeri ----------

pub async fn carousel_page(State(st): State<AppState>, Query(q): Query<Cq>) -> Response {
    let rows = carousel::list_carousels(&st.pool, 100)
        .await
        .unwrap_or_else(|e| {
            eprintln!("DB hatasi (carousel listesi): {e}");
            Vec::new()
        });

    let tpl_options: String = carousel::TEMPLATES
        .iter()
        .map(|t| format!(r#"<option value="{}">{}</option>"#, t.id, ui::esc(t.name)))
        .collect();

    let tpl_cards: String = carousel::TEMPLATES
        .iter()
        .map(|t| {
            format!(
                r#"<button type="button" class="tpl-card" data-id="{id}" onclick="pickTpl('{id}')">
<strong>{name}</strong><span class="muted">{desc}</span></button>"#,
                id = t.id,
                name = ui::esc(t.name),
                desc = ui::esc(t.desc)
            )
        })
        .collect();

    let list = if rows.is_empty() {
        r#"<p class="muted">Henüz kayıtlı carousel yok. Yukarıdan ilkini oluştur.</p>"#.to_string()
    } else {
        rows.iter()
            .map(|r| {
                let tpl = find_tpl(&r.template_id)
                    .map(|t| t.name)
                    .unwrap_or(&r.template_id);
                let n = serde_json::from_str::<carousel::CarouselContent>(&r.content_json)
                    .map(|c| c.slides.len() + 2)
                    .unwrap_or(0);
                format!(
                    r#"<div class="card" style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px">
<div><strong>{title}</strong> <span class="tag">{tpl}</span> <span class="muted">{n} slayt · {date}</span></div>
<div class="row" style="margin-top:0">
<a class="btn btn-glass" href="/carousel/{id}">Aç</a>
<form method="post" action="/carousel/{id}/delete" onsubmit="return confirm('Silinsin mi?')"><button class="btn btn-danger" type="submit">Sil</button></form>
</div></div>"#,
                    title = ui::esc(&r.title),
                    tpl = ui::esc(tpl),
                    n = n,
                    date = ui::esc(&r.created_at),
                    id = r.id
                )
            })
            .collect()
    };

    let body = format!(
        r#"{msg}
<div class="card">
<h2>Yeni Carousel</h2>
<form method="post" action="/carousel/new" class="stack">
<label>Konu / fikir
<textarea name="topic" rows="3" required placeholder="örn. Sabah rutini bozmadan derin çalışma"></textarea></label>
<div class="row">
<label style="flex:1">Başlık (boşsa AI/örnek üretir)
<input name="title" placeholder="opsiyonel"></label>
<label style="flex:1">Şablon
<select name="template_id" id="template_id">{tpl_options}</select></label>
<label style="flex:1">Kullanıcı adı
<input name="handle" placeholder="seninmarkan"></label>
</div>
<div class="row">
<button class="btn" type="submit" name="mode" value="llm">AI ile İçerik Üret</button>
<button class="btn btn-glass" type="submit" name="mode" value="sample">Örnek İçerikle Oluştur</button>
</div>
</form>
</div>
<div class="card">
<h2>Şablon Galerisi</h2>
<p class="muted">Bir şablon seç, yukarıdaki formla oluştur. 13 şablon; hepsi 1080×1350 PNG'ye çevrilir.</p>
<div class="tpl-grid">{tpl_cards}</div>
</div>
<div class="card">
<h2>Kayıtlı Carousel'ler</h2>
{list}
</div>
<script>
function pickTpl(id) {{
  var s = document.getElementById('template_id');
  if (s) s.value = id;
  document.querySelectorAll('.tpl-card').forEach(function(c) {{
    c.classList.toggle('sel', c.dataset.id === id);
  }});
}}
</script>
"#,
        msg = msg_html(&q.msg),
        tpl_options = tpl_options,
        tpl_cards = tpl_cards,
        list = list
    );
    Html(ui::page("Carousel Stüdyosu", &body)).into_response()
}

// ---------- Oluşturma ----------

#[derive(Deserialize)]
pub struct CreateForm {
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub template_id: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub mode: String,
}

pub async fn carousel_create(State(st): State<AppState>, Form(input): Form<CreateForm>) -> Response {
    let tpl_id = if find_tpl(&input.template_id).is_some() {
        input.template_id.clone()
    } else {
        "editorial".to_string()
    };
    let tpl = find_tpl(&tpl_id).unwrap();
    let topic = input.topic.trim().to_string();
    if topic.is_empty() {
        return Redirect::to("/carousel?msg=Konu alanı boş olamaz.").into_response();
    }

    let mut note: Option<String> = None;
    let mut content = if input.mode == "sample" {
        carousel::sample_content(tpl.name)
    } else {
        match llm::Llm::resolve(&st.pool).await {
            Ok(llm) => {
                let (sys, usr) = carousel::generation_prompt(&topic, &tpl_id, "");
                match llm.complete(&sys, &usr, 3000).await {
                    Ok(raw) => match carousel::parse_llm_content(&raw) {
                        Ok(c) => c,
                        Err(e) => {
                            note = Some(format!("AI yanıtı ayrıştırılamadı ({e}); örnek içerikle devam edildi."));
                            carousel::sample_content(tpl.name)
                        }
                    },
                    Err(e) => {
                        note = Some(format!("AI çağrısı başarısız ({e}); örnek içerikle devam edildi."));
                        carousel::sample_content(tpl.name)
                    }
                }
            }
            Err(e) => {
                note = Some(format!("{e} Örnek içerikle devam edildi."));
                carousel::sample_content(tpl.name)
            }
        }
    };

    if !input.title.trim().is_empty() {
        content.title = input.title.trim().to_string();
    }
    if !input.handle.trim().is_empty() {
        content.handle = input.handle.trim().trim_start_matches('@').to_string();
    }
    if content.handle.is_empty() {
        content.handle = "seninmarkan".to_string();
    }

    match carousel::save_carousel(&st.pool, None, &content.title, &tpl_id, &content).await {
        Ok(id) => {
            let m = note.unwrap_or_else(|| format!("'{topic}' için carousel oluşturuldu."));
            Redirect::to(&format!("/carousel/{id}?msg={}", urlencode(&m))).into_response()
        }
        Err(e) => {
            Redirect::to(&format!("/carousel?msg={}", urlencode(&format!("Kaydedilemedi: {e}")))).into_response()
        }
    }
}

// ---------- Detay / düzenleme ----------

pub async fn carousel_detail(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<Cq>,
) -> Response {
    let row = match carousel::get_carousel(&st.pool, id).await {
        Ok(Some(r)) => r,
        Ok(None) => return (axum::http::StatusCode::NOT_FOUND, "Carousel bulunamadi").into_response(),
        Err(e) => {
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Veritabani hatasi: {e}"),
            )
                .into_response()
        }
    };
    let tpl = find_tpl(&row.template_id);
    let tpl_name = tpl.map(|t| t.name).unwrap_or(&row.template_id);
    let content = carousel::parse_content(&row);
    let total = content.slides.len() + 2;

    // Henüz üretilmemiş PNG var mı?
    let dir = crate::render::data_dir()
        .join("carousels")
        .join(id.to_string());
    let has_png = tokio::fs::metadata(dir.join("slide-1.png")).await.is_ok();

    let previews: String = (1..=total)
        .map(|n| {
            format!(
                r#"<figure class="slide-frame"><iframe loading="lazy" src="/carousel/{id}/preview/{n}" title="Slayt {n}"></iframe><figcaption>{n} / {total}</figcaption></figure>"#,
                id = id,
                n = n,
                total = total
            )
        })
        .collect();

    let png_row = if has_png {
        let imgs: String = (1..=total)
            .map(|n| {
                format!(
                    r#"<a href="/carousel/{id}/slide/{n}" target="_blank"><img loading="lazy" src="/carousel/{id}/slide/{n}" alt="Slayt {n}"></a>"#,
                    id = id,
                    n = n
                )
            })
            .collect();
        format!(
            r#"<div class="card"><h2>Üretilen PNG'ler (1080×1350)</h2><div class="png-row">{imgs}</div>
<div class="row"><a class="btn" href="/carousel/{id}/download">ZIP İndir</a></div></div>"#,
            id = id,
            imgs = imgs
        )
    } else {
        String::new()
    };

    let pretty_json = serde_json::to_string_pretty(&content).unwrap_or_else(|_| "{}".into());

    let body = format!(
        r#"{msg}
<div class="card">
<div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px">
<div><h2 style="margin:0">{title}</h2><span class="tag">{tpl}</span> <span class="muted">{n} slayt · {date}</span></div>
<div class="row">
<form method="post" action="/carousel/{id}/render"><button class="btn" type="submit">PNG Üret</button></form>
<a class="btn btn-glass" href="/carousel/{id}/download">ZIP İndir</a>
<a class="btn btn-glass" href="/carousel">← Galeri</a>
</div></div>
</div>
<div class="card">
<h2>Önizleme</h2>
<div class="slide-grid">{previews}</div>
</div>
{png_row}
<div class="card">
<h2>İçerik (JSON düzenle)</h2>
<form method="post" action="/carousel/{id}/save" class="stack">
<label>Başlık<input name="title" value="{title_attr}"></label>
<label>İçerik JSON<textarea name="content_json" rows="16" spellcheck="false">{json}</textarea></label>
<div class="row"><button class="btn" type="submit">Kaydet</button></div>
</form>
</div>
"#,
        msg = msg_html(&q.msg),
        title = ui::esc(&row.title),
        tpl = ui::esc(tpl_name),
        n = total,
        date = ui::esc(&row.created_at),
        id = id,
        previews = previews,
        png_row = png_row,
        title_attr = ui::esc(&row.title),
        json = ui::esc(&pretty_json)
    );
    Html(ui::page("Carousel Stüdyosu", &body)).into_response()
}

#[derive(Deserialize)]
pub struct SaveForm {
    pub title: String,
    pub content_json: String,
}

pub async fn carousel_save(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Form(input): Form<SaveForm>,
) -> Response {
    let row = match carousel::get_carousel(&st.pool, id).await {
        Ok(Some(r)) => r,
        _ => return Redirect::to("/carousel?msg=Carousel bulunamadi.").into_response(),
    };
    let content: carousel::CarouselContent = match serde_json::from_str(&input.content_json) {
        Ok(c) => c,
        Err(e) => {
            return Redirect::to(&format!(
                "/carousel/{id}?msg={}",
                urlencode(&format!("JSON hatasi: {e}"))
            ))
            .into_response()
        }
    };
    let title = if input.title.trim().is_empty() {
        content.title.clone()
    } else {
        input.title.trim().to_string()
    };
    match carousel::save_carousel(&st.pool, Some(id), &title, &row.template_id, &content).await {
        Ok(_) => {
            // Icerik degisti; eski PNG'ler artik gecersiz. Sonraki onizleme/indirme yeniden uretir.
            let dir = crate::render::data_dir()
                .join("carousels")
                .join(id.to_string());
            let _ = tokio::fs::remove_dir_all(&dir).await;
            Redirect::to(&format!("/carousel/{id}?msg=Kaydedildi.")).into_response()
        }
        Err(e) => Redirect::to(&format!(
            "/carousel/{id}?msg={}",
            urlencode(&format!("Kaydedilemedi: {e}"))
        ))
        .into_response(),
    }
}

pub async fn carousel_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let _ = carousel::delete_carousel(&st.pool, id).await;
    let dir = crate::render::data_dir()
        .join("carousels")
        .join(id.to_string());
    let _ = tokio::fs::remove_dir_all(&dir).await;
    Redirect::to("/carousel?msg=Silindi.").into_response()
}

// ---------- Render / ZIP / dosyalar ----------

pub async fn carousel_render(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let row = match carousel::get_carousel(&st.pool, id).await {
        Ok(Some(r)) => r,
        _ => return Redirect::to("/carousel?msg=Carousel bulunamadi.").into_response(),
    };
    let tpl = match find_tpl(&row.template_id) {
        Some(t) => t,
        None => {
            return Redirect::to(&format!("/carousel/{id}?msg=Bilinmeyen şablon.")).into_response()
        }
    };
    let content = carousel::parse_content(&row);
    match carousel::render_carousel(id, tpl, &content).await {
        Ok(names) => Redirect::to(&format!(
            "/carousel/{id}?msg={}",
            urlencode(&format!("{} slayt PNG'ye çevrildi.", names.len()))
        ))
        .into_response(),
        Err(e) => Redirect::to(&format!(
            "/carousel/{id}?msg={}",
            urlencode(&format!("Render hatasi: {e}"))
        ))
        .into_response(),
    }
}

pub async fn carousel_download(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let row = match carousel::get_carousel(&st.pool, id).await {
        Ok(Some(r)) => r,
        _ => return (axum::http::StatusCode::NOT_FOUND, "Carousel bulunamadi").into_response(),
    };
    let tpl = match find_tpl(&row.template_id) {
        Some(t) => t,
        None => return (axum::http::StatusCode::NOT_FOUND, "Bilinmeyen sablon").into_response(),
    };
    let content = carousel::parse_content(&row);
    let total = content.slides.len() + 2;

    // PNG yoksa önce üret.
    let dir = crate::render::data_dir()
        .join("carousels")
        .join(id.to_string());
    let rendered: Vec<String> = match tokio::fs::metadata(dir.join("slide-1.png")).await {
        Ok(_) => (1..=total).map(|n| format!("slide-{n}.png")).collect(),
        Err(_) => match carousel::render_carousel(id, tpl, &content).await {
            Ok(names) => names,
            Err(e) => {
                return (
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    format!("PNG uretilemedi: {e}"),
                )
                    .into_response()
            }
        },
    };

    match carousel::zip_carousel(id, &rendered).await {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, "application/zip".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"carousel-{id}.zip\""),
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("ZIP olusturulamadi: {e}"),
        )
            .into_response(),
    }
}

/// Canlı HTML önizleme (slayt kaynağı).
pub async fn carousel_preview(State(st): State<AppState>, Path((id, n)): Path<(i64, usize)>) -> Response {
    let row = match carousel::get_carousel(&st.pool, id).await {
        Ok(Some(r)) => r,
        _ => return (axum::http::StatusCode::NOT_FOUND, "Carousel bulunamadi").into_response(),
    };
    let Some(tpl) = find_tpl(&row.template_id) else {
        return (axum::http::StatusCode::NOT_FOUND, "Bilinmeyen sablon").into_response();
    };
    let content = carousel::parse_content(&row);
    let htmls = carousel::render_all_html(tpl, &content);
    match htmls.get(n.saturating_sub(1)) {
        Some(h) => ([(header::CONTENT_TYPE, "text/html; charset=utf-8".to_string())], h.clone()).into_response(),
        None => (axum::http::StatusCode::NOT_FOUND, "Slayt yok").into_response(),
    }
}

/// Üretilmiş PNG sunumu.
pub async fn carousel_slide_png(Path((id, n)): Path<(i64, usize)>) -> Response {
    if !(1..=30).contains(&n) {
        return (axum::http::StatusCode::BAD_REQUEST, "Gecersiz slayt").into_response();
    }
    let path = crate::render::data_dir()
        .join("carousels")
        .join(id.to_string())
        .join(format!("slide-{n}.png"));
    match tokio::fs::read(&path).await {
        Ok(bytes) => (
            [(header::CONTENT_TYPE, "image/png".to_string())],
            bytes,
        )
            .into_response(),
        Err(_) => (axum::http::StatusCode::NOT_FOUND, "PNG yok; once 'PNG Uret'").into_response(),
    }
}
