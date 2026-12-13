mod ads;
mod ads_ui;
mod carousel;
mod carousel_ui;
mod collect;
mod db;
mod saved;
mod embed;
mod llm;
mod mcp;
mod publish;
mod render;
mod tools_ui;
mod transcribe;
mod ui;

use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Form, Multipart, Path, Query, Request, State},
    http::{header, Method, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::path::PathBuf;

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
}

#[derive(sqlx::FromRow)]
struct Project {
    id: i64,
    name: String,
    product_desc: String,
    niche: String,
    brand_style: String,
    memory_notes: String,
}

#[tokio::main]
async fn main() {
    let db_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| default_db_url());
    render::ensure_dirs();
    let pool = db::connect(&db_url).await;
    // Asistan ek dosya kolonu (idempotent; eski DB'lerde de çalışır).
    let _ = sqlx::query("ALTER TABLE messages ADD COLUMN attachment TEXT")
        .execute(&pool)
        .await;
    if let Err(e) = carousel::ensure_schema(&pool).await {
        eprintln!("carousels tablosu olusturulamadi: {e}");
    }
    if let Err(e) = saved::ensure_schema(&pool).await {
        eprintln!("saved_items tablosu olusturulamadi: {e}");
    }

    if std::env::args().nth(1).as_deref() == Some("mcp") {
        render::ensure_dirs();
        mcp::run(pool).await;
        return;
    }

    warn_missing_media_tools().await;

    let app = Router::new()
        .route("/", get(|| async { Redirect::to("/projects") }))
        .route("/projects", get(list_projects))
        .route("/projects/new", get(new_project_form))
        .route("/projects", post(create_project))
        .route("/projects/{id}", get(project_detail))
        .route("/projects/{id}/memory", post(project_save_memory))
        .route("/projects/{id}/delete", post(delete_project))
        .route("/viral", get(viral_page))
        .route("/viral/scan", post(viral_scan))
        .route("/viral/add", post(viral_add_manual))
        .route("/viral/{id}", get(viral_detail))
        .route("/viral/{id}/analyze", post(viral_analyze))
        .route("/viral/{id}/delete", post(viral_delete))
        .route("/kaydet", post(kaydet))
        .route("/koleksiyon", get(koleksiyon_page))
        .route("/koleksiyon/{id}/delete", post(koleksiyon_delete))
        .route("/reklamlar", get(ads_ui::reklamlar_page))
        .route("/rakipler", get(tools_ui::rakipler_page))
        .route("/rakipler/add", post(tools_ui::rakipler_add))
        .route("/rakipler/check-all", post(tools_ui::rakipler_check_all))
        .route("/rakipler/{id}/check", post(tools_ui::rakipler_check))
        .route("/rakipler/{id}/delete", post(tools_ui::rakipler_delete))
        .route("/senaryo", get(senaryo_page))
        .route("/senaryo/generate", post(senaryo_generate))
        .route("/senaryo/{id}", get(senaryo_detail))
        .route("/senaryo/{id}/score", post(senaryo_score))
        .route("/senaryo/{id}/teleprompter", get(tools_ui::teleprompter_page))
        .route("/senaryo/{id}/delete", post(senaryo_delete))
        .route("/araclar", get(tools_ui::araclar_page))
        .route("/araclar/transcript", post(tools_ui::araclar_transcript))
        .route("/araclar/clip", post(tools_ui::araclar_clip))
        .route("/asistan", get(asistan_page))
        .route("/asistan/send", post(asistan_send))
        .route("/asistan/clear", post(asistan_clear))
        .route("/ayarlar", get(ayarlar_page))
        .route("/ayarlar", post(ayarlar_save))
        .route("/ayarlar/account", post(ayarlar_add_account))
        .route("/ayarlar/account/{id}/delete", post(ayarlar_delete_account))
        .route("/oauth/tiktok/start", get(oauth_tiktok_start))
        .route("/oauth/tiktok/callback", get(oauth_tiktok_callback))
        .route("/oauth/instagram/start", get(oauth_instagram_start))
        .route("/oauth/instagram/callback", get(oauth_instagram_callback))
        .route("/kurgu", get(kurgu_page))
        .route("/kurgu/render", post(kurgu_render))
        .route("/kurgu/{id}", get(kurgu_detail))
        .route("/kurgu/{id}/delete", post(kurgu_delete))
        .route("/carousel", get(carousel_ui::carousel_page))
        .route("/carousel/new", post(carousel_ui::carousel_create))
        .route("/carousel/{id}", get(carousel_ui::carousel_detail))
        .route("/carousel/{id}/save", post(carousel_ui::carousel_save))
        .route("/carousel/{id}/render", post(carousel_ui::carousel_render))
        .route("/carousel/{id}/download", get(carousel_ui::carousel_download))
        .route("/carousel/{id}/delete", post(carousel_ui::carousel_delete))
        .route("/carousel/{id}/preview/{n}", get(carousel_ui::carousel_preview))
        .route("/carousel/{id}/slide/{n}", get(carousel_ui::carousel_slide_png))
        .route("/paylasimlar", get(paylasimlar_page))
        .route("/paylasimlar/publish", post(paylasimlar_publish))
        .route("/paylasimlar/{id}/sync", post(paylasimlar_sync))
        .route("/paylasimlar/{id}/delete", post(paylasimlar_delete))
        .route("/strateji", get(strateji_page))
        .route("/strateji/generate", post(strateji_generate))
        .route("/strateji/{id}/delete", post(strateji_delete))
        .route("/files/uploads/{name}", get(serve_upload))
        .route("/files/renders/{name}", get(serve_render_file))
        .route("/files/{name}", get(serve_any_file))
        .route("/assets/{name}", get(serve_asset))
        .route(
            "/static/app.css",
            get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], ui::CSS) }),
        )
        .layer(DefaultBodyLimit::max(250 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            AppState { pool: pool.clone() },
            guard,
        ))
        .with_state(AppState { pool: pool.clone() });

    let addr = std::env::var("LARA_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".into());
    render::ensure_dirs();
    let _ = sqlx::query(
        "UPDATE renders SET status='failed', error='Sunucu yeniden baslatildi' WHERE status IN ('queued','processing')",
    )
    .execute(&pool)
    .await;
    let _ = sqlx::query(
        "UPDATE posts SET status='failed', error='Sunucu yeniden baslatildi' WHERE status IN ('queued','processing')",
    )
    .execute(&pool)
    .await;
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("adres baglanamadi");
    println!("Lara calisiyor: http://{addr}");
    axum::serve(listener, app).await.expect("sunucu hatasi");
}

/// Veritabani URL'i: DATABASE_URL > LARA_DB > LARA_DATA_DIR/lara.db > ./lara.db (varsa) > veri dizini.
/// Her durumda mutlak yol doner; MCP env'i ve baglanti ayni dosyayi gosterir.
fn default_db_url() -> String {
    let fwd = |p: std::path::PathBuf| -> String {
        p.to_string_lossy().replace('\\', "/")
    };
    if let Ok(d) = std::env::var("LARA_DB") {
        let t = d.trim().to_string();
        if !t.is_empty() {
            return if t.starts_with("sqlite:") {
                t
            } else {
                format!("sqlite:{}", fwd(PathBuf::from(&t)))
            };
        }
    }
    if std::env::var("LARA_DATA_DIR").map(|d| !d.trim().is_empty()).unwrap_or(false) {
        return format!("sqlite:{}", fwd(render::data_dir().join("lara.db")));
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("lara.db").exists() {
        return format!("sqlite:{}", fwd(cwd.join("lara.db")));
    }
    format!("sqlite:{}", fwd(render::data_dir().join("lara.db")))
}

// ---------- Yardimcilar ----------
fn db_log(ctx: &str, e: &dyn std::fmt::Display) {
    eprintln!("DB hatasi ({ctx}): {e}");
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>())
    }
}

pub(crate) fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn template_label(t: &str) -> &'static str {
    match t {
        "captions_only" => "Sadece Altyazi",
        "clean_9x16" => "Temiz 9:16 Dikey Kesim",
        "comment_reply" => "Yorum Yanit Balonu (9:16)",
        "bad_good_great" => "Kotu / Iyi / Efsane",
        "before_after" => "Oncesi / Sonrasi",
        "top5_list" => "Top 5 Geri Sayim",
        "vs_compare" => "Kontrast / Karsilastirma",
        _ => "Hook + Altyazi + CTA",
    }
}

// ---------- Projelerim ----------
async fn count_table(pool: &SqlitePool, sql: &str, warn: &mut Option<String>) -> i64 {
    sqlx::query_scalar::<_, i64>(sql)
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| {
            db_log("sayac sorgusu", &e);
            if warn.is_none() {
                *warn = Some(format!("{e}"));
            }
            0
        })
}

fn db_warn_box(warn: &Option<String>) -> String {
    warn.as_ref()
        .map(|e| format!(r#"<div class="err-box">Veritabanindan bazi veriler okunamadi: {}. Sayfa eksik gorunebilir.</div>"#, ui::esc(e)))
        .unwrap_or_default()
}

/// Stüdyo özeti hero bloğu. data-scroll-* marker'ları scroll-linked vitrini besler.
const HERO_HTML: &str = r#"<section class="hero-glass" data-scroll-scene>
<div class="hero-layout">
  <div data-scroll-title>
    <h1 class="editorial-lead">Fikirden yayına: viral hook, senaryo ve 9:16 kurgu tek stüdyoda.</h1>
    <p class="muted">Lara dört modülle çalışır — analist, senarist, kurgu şefi ve direktör. Görevi yaz, gerisini o yürütür.</p>
    <form method="post" action="/asistan/send" class="chat-form" style="margin-top:0">
      <input name="text" required placeholder="Görev: kahve nişinde 3 hook ve 30 sn senaryo" style="flex:1">
      <button class="btn" type="submit">Görevi ver</button>
    </form>
    <div class="row">
      <a class="btn btn-sm btn-ghost" href="/viral">Viral tara</a>
    </div>
  </div>
  <div class="hero-portrait-card" data-scroll-card>
    <img src="/assets/lara-director.jpg" alt="Lara Baş Kreatif Direktör">
    <div class="hero-portrait-caption">
      <span><strong>Lara · Baş Kreatif Direktör</strong></span>
      <a class="video-link" href="/asistan">Sohbete Aç &rarr;</a>
    </div>
  </div>
</div>
</section>"#;

async fn list_projects(State(st): State<AppState>) -> Response {
    let mut db_warn: Option<String> = None;
    let projects = sqlx::query_as::<_, Project>(
        "SELECT id, name, product_desc, niche, brand_style, memory_notes FROM projects ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("proje listesi", &e);
        db_warn = Some(e.to_string());
        Vec::new()
    });

    let c_videos = count_table(&st.pool, "SELECT COUNT(*) FROM videos", &mut db_warn).await;
    let c_comps = count_table(&st.pool, "SELECT COUNT(*) FROM competitors", &mut db_warn).await;
    let c_scripts = count_table(&st.pool, "SELECT COUNT(*) FROM scripts", &mut db_warn).await;
    let c_renders = count_table(&st.pool, "SELECT COUNT(*) FROM renders WHERE status = 'done'", &mut db_warn).await;
    let c_posts = count_table(&st.pool, "SELECT COUNT(*) FROM posts WHERE status = 'published'", &mut db_warn).await;

    let top_videos = sqlx::query_as::<_, (i64, String, String, String, Option<i64>)>(
        "SELECT id, platform, title, url, views FROM videos ORDER BY COALESCE(views, 0) DESC, id DESC LIMIT 4",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("one cikan videolar", &e);
        if db_warn.is_none() {
            db_warn = Some(e.to_string());
        }
        Vec::new()
    });

    let recent_renders = sqlx::query_as::<_, (i64, String, String, String)>(
        "SELECT id, template, status, created_at FROM renders ORDER BY id DESC LIMIT 4",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("son kurgular", &e);
        if db_warn.is_none() {
            db_warn = Some(e.to_string());
        }
        Vec::new()
    });
    let db_warn_html = db_warn_box(&db_warn);

    let hero_html = [HERO_HTML, r#"

<section class="agents-stage">
  <div class="agents-stage-head">
    <span>Uzmanların üzerine gel — görevini gör, tıkla</span>
    <span class="live-pill">4 modül</span>
  </div>
  <div class="agents-roster">
    <a class="agent-figure" href="/asistan">
      <img src="/assets/lara-director.jpg" alt="Lara Direktör">
      <div class="agent-tooltip"><small>AI Komuta &amp; Sohbet</small><b>Lara · Baş Direktör</b></div>
      <div class="agent-meta"><strong>Direktör</strong><span>AI Asistan &amp; Yayın</span></div>
    </a>
    <a class="agent-figure" href="/viral">
      <img src="/assets/lara-scout.jpg" alt="Lara Analist">
      <div class="agent-tooltip"><small>Trend &amp; Rakip İstihbaratı</small><b>Lara · Viral Analist</b></div>
      <div class="agent-meta"><strong>Analist</strong><span>Viral &amp; Rakip Avcısı</span></div>
    </a>
    <a class="agent-figure" href="/senaryo">
      <img src="/assets/lara-main.jpg" alt="Lara Senarist">
      <div class="agent-tooltip"><small>Kanca, Senaryo &amp; Strateji</small><b>Lara · Baş Senarist</b></div>
      <div class="agent-meta"><strong>Senarist</strong><span>Hook &amp; 7 Gün Plan</span></div>
    </a>
    <a class="agent-figure" href="/kurgu">
      <img src="/assets/lara-editor.jpg" alt="Lara Kurgu Şefi">
      <div class="agent-tooltip"><small>9:16 FFmpeg &amp; Altyazı</small><b>Lara · Kurgu Şefi</b></div>
      <div class="agent-meta"><strong>Kurgu Şefi</strong><span>Jump-Cut &amp; Klip</span></div>
    </a>
  </div>
  <div class="agents-live-bar">Araştırma · senaryo · 9:16 kurgu · yayın</div>
</section>"#].concat();

    let stats_html = format!(
        r#"<div class="bento-frame"><div class="stats-grid">
<a class="stat" href="/projects"><div class="stat-top"><span>Projeler</span></div><strong>{}</strong><div class="stat-foot">Aktif marka</div></a>
<a class="stat" href="/viral"><div class="stat-top"><span>Viral Arşiv</span></div><strong>{c_videos}</strong><div class="stat-foot">Kayıtlı video</div></a>
<a class="stat" href="/rakipler"><div class="stat-top"><span>Rakip Takibi</span></div><strong>{c_comps}</strong><div class="stat-foot">İzlenen hesap</div></a>
<a class="stat" href="/senaryo"><div class="stat-top"><span>Senaryolar</span></div><strong>{c_scripts}</strong><div class="stat-foot">Çekime hazır</div></a>
<a class="stat" href="/kurgu"><div class="stat-top"><span>9:16 Kurgu</span></div><strong>{c_renders}</strong><div class="stat-foot">Tamamlanan</div></a>
<a class="stat" href="/paylasimlar"><div class="stat-top"><span>Paylaşımlar</span></div><strong>{c_posts}</strong><div class="stat-foot">Yayında</div></a>
</div></div>"#,
        projects.len()
    );

    let items = if projects.is_empty() {
        r#"<div class="card"><p class="muted" style="margin-bottom:12px">Henüz marka veya ürün projesi eklenmedi. İlk projeni oluşturduğunda Lara senaryolarını buna göre kişiselleştirir.</p><a class="btn btn-sm" href="/projects/new">+ İlk Projeyi Oluştur</a></div>"#.to_string()
    } else {
        projects
            .iter()
            .map(|p| {
                let nc = if p.niche.is_empty() {
                    String::new()
                } else {
                    format!(r#" &nbsp;<span class="tag">{}</span>"#, ui::esc(&p.niche))
                };
                let desc = if p.product_desc.is_empty() {
                    String::new()
                } else {
                    format!(
                        r#"<p class="muted" style="margin:6px 0 0">{}</p>"#,
                        ui::esc(&truncate(&p.product_desc, 140))
                    )
                };
                format!(
                    r#"<a class="project-link" href="/projects/{id}"><div class="card"><strong>{name}</strong>{nich}{desc}</div></a>"#,
                    id = p.id,
                    name = ui::esc(&p.name),
                    nich = nc,
                    desc = desc
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let viral_feed = if top_videos.is_empty() {
        r#"<p class="muted" style="margin:0">Henüz viral video kaydı yok. <a class="video-link" href="/viral">Viral Arşiv'den tarayın &rarr;</a></p>"#.to_string()
    } else {
        top_videos
            .iter()
            .map(|(vid, plat, title, url, views)| {
                let t = if title.trim().is_empty() { truncate(url, 44) } else { truncate(title, 48) };
                let vw = views.map(|v| format!("{v} izlenme")).unwrap_or_else(|| "—".into());
                format!(
                    r#"<div class="feed-item"><div><a href="/viral/{vid}">{t}</a><div class="muted" style="font-size:.78rem">{plat} · {vw}</div></div><span class="tag">{plat}</span></div>"#,
                    t = ui::esc(&t),
                    plat = ui::esc(plat),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let render_feed = if recent_renders.is_empty() {
        r#"<p class="muted" style="margin:0">Henüz kurgu işlemi yok. <a class="video-link" href="/kurgu">Kurgu Stüdyosu'na git &rarr;</a></p>"#.to_string()
    } else {
        recent_renders
            .iter()
            .map(|(rid, tpl, status, date)| {
                let sc = match status.as_str() {
                    "done" => "done",
                    "failed" => "failed",
                    _ => "queued",
                };
                format!(
                    r#"<div class="feed-item"><div><a href="/kurgu/{rid}">Kurgu #{rid} · {tpl}</a><div class="muted" style="font-size:.78rem">{date}</div></div><span class="tag {sc}">{status}</span></div>"#,
                    tpl = ui::esc(template_label(tpl)),
                    date = ui::esc(date),
                    status = ui::esc(status),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let body = format!(
        r#"{db_warn_html}{hero_html}{stats_html}
<div class="dash-columns">
  <div>
    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
      <h2 style="margin:0">Marka &amp; Ürün Projelerim</h2>
      <a class="btn btn-sm" href="/projects/new">+ Yeni Proje</a>
    </div>
    {items}
  </div>
  <div>
    <h2 style="margin:0 0 10px">Canlı Stüdyo Akışı</h2>
    <div class="card"><h3>Öne Çıkan Viral Videolar</h3>{viral_feed}</div>
    <div class="card"><h3>Son 9:16 Kurgular</h3>{render_feed}</div>
  </div>
</div>"#
    );
    Html(ui::page("Projelerim", &body)).into_response()
}

async fn new_project_form(Query(q): Query<AyarlarQuery>) -> Response {
    let msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();
    let body = format!(r#"<h1>Yeni proje</h1>{msg}<form method="post" action="/projects" class="card">
<label>Proje adi</label><input name="name" required autofocus placeholder="Orn. Anadolu Mobilya">
<label>Nis</label><input name="niche" placeholder="Orn. mobilya">
<label>Urun/Marka</label><textarea name="product_desc" placeholder="Ne satiyorsun? Hedef kitlen kim?"></textarea>
<div class="row"><button class="btn" type="submit">Kaydet</button><a class="btn btn-ghost" href="/projects">Vazgec</a></div></form>"#, msg = msg);
    Html(ui::page("Yeni proje", &body)).into_response()
}

#[derive(Deserialize)]
struct NewProject {
    name: String,
    #[serde(default)]
    niche: String,
    #[serde(default)]
    product_desc: String,
}

async fn create_project(State(st): State<AppState>, Form(input): Form<NewProject>) -> Response {
    let name = input.name.trim();
    if name.is_empty() {
        return Redirect::to("/projects/new").into_response();
    }
    match sqlx::query("INSERT INTO projects (name, niche, product_desc) VALUES (?,?,?)")
        .bind(name)
        .bind(input.niche.trim())
        .bind(input.product_desc.trim())
        .execute(&st.pool)
        .await
    {
        Ok(_) => Redirect::to("/projects").into_response(),
        Err(e) => {
            db_log("proje olustur", &e);
            Redirect::to(&format!("/projects/new?msg={}", urlencode(&format!("Proje kaydedilemedi: {e}")))).into_response()
        }
    }
}

#[derive(Deserialize)]
struct ProjectMemoryForm {
    #[serde(default)]
    brand_style: String,
    #[serde(default)]
    memory_notes: String,
}

async fn project_detail(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<AyarlarQuery>,
) -> Response {
    let p = match sqlx::query_as::<_, Project>(
        "SELECT id, name, product_desc, niche, brand_style, memory_notes FROM projects WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await
    {
        Ok(p) => p,
        Err(e) => {
            db_log("proje detay", &e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Veritabani hatasi").into_response();
        }
    };
    let Some(p) = p else {
        return (StatusCode::NOT_FOUND, "Proje bulunamadi").into_response();
    };

    let scripts = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, title FROM scripts WHERE project_id = ? ORDER BY id DESC LIMIT 10",
    )
    .bind(id)
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("proje senaryolari", &e);
        Vec::new()
    });

    let renders = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, template, status FROM renders WHERE project_id = ? ORDER BY id DESC LIMIT 10",
    )
    .bind(id)
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("proje kurgulari", &e);
        Vec::new()
    });

    let niche = if p.niche.is_empty() {
        String::new()
    } else {
        format!(r#" <span class="tag">{}</span>"#, ui::esc(&p.niche))
    };
    let desc = if p.product_desc.is_empty() {
        "<span class=\"muted\">Henuz tanim yok.</span>".into()
    } else {
        ui::esc(&p.product_desc).replace('\n', "<br>")
    };

    let scripts_html = if scripts.is_empty() {
        r#"<p class="muted">Bu projeye ait senaryo yok.</p>"#.into()
    } else {
        scripts
            .iter()
            .map(|(sid, title)| {
                format!(
                    r#"<div><a class="video-link" href="/senaryo/{sid}">{}</a></div>"#,
                    ui::esc(title)
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let renders_html = if renders.is_empty() {
        r#"<p class="muted">Bu projeye ait kurgu yok.</p>"#.into()
    } else {
        renders
            .iter()
            .map(|(rid, tpl, status)| {
                format!(
                    r#"<div><a class="video-link" href="/kurgu/{rid}">Kurgu #{rid}</a> ({tpl}) <span class="tag {status}">{status}</span></div>"#,
                    tpl = ui::esc(template_label(tpl)),
                    status = ui::esc(status)
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();

    let body = format!(
        r#"<p><a href="/projects" class="muted">&larr; Projeler</a></p>
<h1>{name}{nich}</h1>{msg}
<div class="card"><p>{desc}</p>
<div class="row"><a class="btn" href="/senaryo">Senaryo Atölyesi</a><a class="btn btn-ghost" href="/kurgu">Kurgu Stüdyosu</a><a class="btn btn-ghost" href="/viral">Viral Arşiv</a></div></div>
<form method="post" action="/projects/{id}/memory" class="card">
<h2>Marka Stili &amp; Hafıza</h2>
<p class="muted">Senaryo ve haftalik strateji uretilirken otomatik kullanilir.</p>
<label>Marka Tonu / Stili</label><input name="brand_style" value="{brand_style}" placeholder="Orn. samimi, hizli, mizahi, premium, fiyat odakli degil">
<label>Hafiza Notlari (kampanya, yasak kelimeler, hedef kitle)</label><textarea name="memory_notes" placeholder="Orn. Kargo bedava vurgusu yap; rakip ismi anma; 25-35 yas odakli.">{memory_notes}</textarea>
<div class="row"><button class="btn" type="submit">Hafizayi Kaydet</button></div>
</form>
<div class="grid2">
<div class="card"><h3>Senaryolar</h3>{scripts_html}</div>
<div class="card"><h3>Kurgular</h3>{renders_html}</div>
</div>
<form method="post" action="/projects/{id}/delete" onsubmit="return confirm('Projeyi silmek istedigine emin misin?')"><button class="btn btn-ghost danger">Projeyi Sil</button></form>"#,
        name = ui::esc(&p.name),
        nich = niche,
        msg = msg,
        desc = desc,
        brand_style = ui::esc(&p.brand_style),
        memory_notes = ui::esc(&p.memory_notes),
        scripts_html = scripts_html,
        renders_html = renders_html,
        id = p.id
    );
    Html(ui::page(&p.name, &body)).into_response()
}

async fn project_save_memory(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Form(input): Form<ProjectMemoryForm>,
) -> Response {
    match sqlx::query("UPDATE projects SET brand_style = ?, memory_notes = ? WHERE id = ?")
        .bind(input.brand_style.trim())
        .bind(input.memory_notes.trim())
        .bind(id)
        .execute(&st.pool)
        .await
    {
        Ok(_) => Redirect::to(&format!("/projects/{id}?msg=Marka%20hafizasi%20kaydedildi")).into_response(),
        Err(e) => {
            db_log("marka hafizasi kaydet", &e);
            Redirect::to(&format!("/projects/{id}?msg={}", urlencode(&format!("Hafiza kaydedilemedi: {e}")))).into_response()
        }
    }
}

async fn delete_project(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    if let Err(e) = sqlx::query("DELETE FROM projects WHERE id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        db_log("proje sil", &e);
    }
    Redirect::to("/projects").into_response()
}

// ---------- Viral Arşiv & Derin Arama ----------
const VIDEO_COLS: &str = "id, platform, url, title, author, views, likes, author_avg_views, hook, format, niche, language, difficulty, sells_product, analysis_json, fetched_at";

#[derive(sqlx::FromRow)]
struct Video {
    id: i64,
    platform: String,
    url: String,
    title: String,
    author: String,
    views: Option<i64>,
    likes: Option<i64>,
    author_avg_views: Option<i64>,
    hook: String,
    format: String,
    niche: String,
    language: String,
    difficulty: String,
    sells_product: i64,
    analysis_json: String,
    fetched_at: String,
}

#[derive(Deserialize)]
struct MsgQuery {
    msg: Option<String>,
    q: Option<String>,
    platform: Option<String>,
    days: Option<String>,
    min_views: Option<String>,
    min_outlier: Option<String>,
    min_likes: Option<String>,
    sort: Option<String>,
    difficulty: Option<String>,
    sells_product: Option<String>,
    varyasyon_id: Option<i64>,
    varyasyon_url: Option<String>,
}

#[derive(Deserialize)]
struct ScanForm {
    query: String,
    #[serde(default)]
    niche: String,
}

#[derive(Deserialize)]
struct ManualVideoForm {
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    platform: String,
    #[serde(default)]
    niche: String,
    #[serde(default)]
    hook: String,
    #[serde(default)]
    format: String,
    #[serde(default)]
    views: Option<String>,
    #[serde(default)]
    likes: Option<String>,
    #[serde(default)]
    author_avg_views: Option<String>,
    #[serde(default)]
    sells_product: Option<String>,
}

pub(crate) fn compute_outlier_multiplier(
    views: Option<i64>,
    author_avg: Option<i64>,
    fallback_avg: Option<f64>,
) -> Option<f64> {
    let v = views.filter(|&x| x > 0)? as f64;
    let base = author_avg
        .filter(|&x| x > 0)
        .map(|x| x as f64)
        .or_else(|| fallback_avg.filter(|&x| x > 0.0))?;
    Some((v / base * 10.0).round() / 10.0)
}

fn build_outlier_map(videos: &[Video]) -> (std::collections::HashMap<String, f64>, Option<f64>) {
    use std::collections::HashMap;
    let mut by_author: HashMap<String, (f64, usize)> = HashMap::new();
    let mut global_sum = 0.0f64;
    let mut global_cnt = 0usize;

    for v in videos {
        if let Some(vw) = v.views.filter(|&x| x > 0) {
            let f = vw as f64;
            global_sum += f;
            global_cnt += 1;
            let key = v.author.trim().to_lowercase();
            if !key.is_empty() {
                let entry = by_author.entry(key).or_insert((0.0, 0));
                entry.0 += f;
                entry.1 += 1;
            }
        }
    }

    let author_avgs = by_author
        .into_iter()
        .filter(|(_, (_, cnt))| *cnt >= 2)
        .map(|(k, (sum, cnt))| (k, sum / cnt as f64))
        .collect();
    let global_avg = if global_cnt > 0 {
        Some(global_sum / global_cnt as f64)
    } else {
        None
    };
    (author_avgs, global_avg)
}

fn video_outlier(
    v: &Video,
    author_avgs: &std::collections::HashMap<String, f64>,
    global_avg: Option<f64>,
) -> Option<f64> {
    let a_avg = author_avgs.get(&v.author.trim().to_lowercase()).copied();
    let base_fallback = a_avg.or(global_avg);
    compute_outlier_multiplier(v.views, v.author_avg_views, base_fallback)
}

async fn fetch_filtered_videos(
    pool: &SqlitePool,
    platform: &str,
    days: Option<i64>,
    min_views: Option<i64>,
    difficulty: &str,
    sells_product: bool,
) -> Result<Vec<Video>, String> {
    let mut sql = format!("SELECT {VIDEO_COLS} FROM videos WHERE 1=1");
    if !platform.is_empty() && platform != "all" {
        sql.push_str(" AND lower(platform) = lower(?)");
    }
    if let Some(d) = days
        && matches!(d, 7 | 30 | 90 | 365)
    {
        sql.push_str(&format!(" AND fetched_at >= datetime('now', '-{d} days')"));
    }
    if min_views.is_some() {
        sql.push_str(" AND COALESCE(views, 0) >= ?");
    }
    if !difficulty.is_empty() && difficulty != "all" {
        sql.push_str(" AND lower(difficulty) = lower(?)");
    }
    if sells_product {
        sql.push_str(" AND sells_product = 1");
    }
    sql.push_str(" ORDER BY fetched_at DESC, id DESC LIMIT 500");

    let mut query = sqlx::query_as::<_, Video>(&sql);
    if !platform.is_empty() && platform != "all" {
        query = query.bind(platform);
    }
    if let Some(mv) = min_views {
        query = query.bind(mv);
    }
    if !difficulty.is_empty() && difficulty != "all" {
        query = query.bind(difficulty);
    }
    query.fetch_all(pool).await.map_err(|e| {
        db_log("viral arsiv sorgusu", &e);
        e.to_string()
    })
}

async fn viral_page(State(st): State<AppState>, Query(q): Query<MsgQuery>) -> Response {
    let search_q = q.q.as_deref().unwrap_or("").trim().to_string();
    let platform = q.platform.as_deref().unwrap_or("all").trim().to_string();
    let days = q
        .days
        .as_deref()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|&d| matches!(d, 7 | 30 | 90 | 365));
    let min_views = q
        .min_views
        .as_deref()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|&v| v > 0);
    let min_outlier = q
        .min_outlier
        .as_deref()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|&v| v > 0.0);
    let min_likes = q
        .min_likes
        .as_deref()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|&v| v > 0);
    let sort_by = q.sort.as_deref().unwrap_or("newest").trim().to_string();
    let difficulty = q.difficulty.as_deref().unwrap_or("all").trim().to_string();
    let sells_only = q.sells_product.as_deref() == Some("1");
    let var_url = q.varyasyon_url.as_deref().unwrap_or("").trim().to_string();

    let mut db_warn: Option<String> = None;
    let all_for_avg = fetch_filtered_videos(&st.pool, "all", None, None, "all", false)
        .await
        .unwrap_or_else(|e| {
            db_warn = Some(e);
            Vec::new()
        });
    let (author_avgs, global_avg) = build_outlier_map(&all_for_avg);

    let (mut scored, is_semantic, banner_note): (Vec<(Video, Option<f32>)>, bool, String) =
        if let Some(vid) = q.varyasyon_id {
            let list = find_variation_videos(&st.pool, Some(vid), "", 30).await;
            (list, true, format!("Video #{vid} icin benzer varyasyonlar siralandi."))
        } else if !var_url.is_empty() {
            let looks_like_url = var_url.starts_with("http://") || var_url.starts_with("https://");
            if looks_like_url {
                // Gercek URL cozumleme/indirme yok; once arsivde tam URL eslesmesi ara.
                let found = sqlx::query_as::<_, Video>(&format!("SELECT {VIDEO_COLS} FROM videos WHERE url = ?"))
                    .bind(&var_url)
                    .fetch_optional(&st.pool)
                    .await;
                match found {
                    Ok(Some(v)) => {
                        let list = find_variation_videos(&st.pool, Some(v.id), "", 30).await;
                        (list, true, format!("'{var_url}' arsivde #{} olarak bulundu; benzer varyasyonlar siralandi.", v.id))
                    }
                    Ok(None) => {
                        if search_q.is_empty() {
                            (
                                Vec::new(),
                                true,
                                "Bu URL arsivde yok; video analizi (transcript/indirme) yapilmaz. Videoyu once 'Elle Ekle' ile arsive ekleyin, ya da arama kutusuna konu/baslik yazarak arayin.".to_string(),
                            )
                        } else {
                            let list = find_variation_videos(&st.pool, None, &search_q, 30).await;
                            (list, true, format!("'{var_url}' arsivde yok; '{search_q}' anahtar kelimesiyle araniyor (URL çözümlenmedi)."))
                        }
                    }
                    Err(e) => {
                        db_log("varyasyon url arama", &e);
                        (Vec::new(), true, format!("Arsiv sorgusu basarisiz: {e}"))
                    }
                }
            } else {
                // URL degil: serbest anahtar kelime aramasi (durust etiketli)
                let list = find_variation_videos(&st.pool, None, &var_url, 30).await;
                (list, true, format!("'{var_url}' anahtar kelimeleriyle (arşivdeki metin eslesmesi) siralandi — video icerigi analiz edilmedi."))
            }
        } else {
            let videos = fetch_filtered_videos(
                &st.pool,
                &platform,
                days,
                min_views,
                &difficulty,
                sells_only,
            )
            .await
            .unwrap_or_else(|e| {
                db_warn = Some(e);
                Vec::new()
            });
            if search_q.is_empty() {
                (videos.into_iter().map(|v| (v, None)).collect(), false, String::new())
            } else {
                (search_scored(&st.pool, &search_q, videos).await, true, String::new())
            }
        };

    if let Some(mo) = min_outlier {
        scored.retain(|(v, _)| video_outlier(v, &author_avgs, global_avg).unwrap_or(0.0) >= mo);
    }
    if let Some(ml) = min_likes {
        scored.retain(|(v, _)| v.likes.unwrap_or(0) >= ml);
    }
    if sort_by == "outlier" {
        scored.sort_by(|a, b| {
            let oa = video_outlier(&a.0, &author_avgs, global_avg).unwrap_or(0.0);
            let ob = video_outlier(&b.0, &author_avgs, global_avg).unwrap_or(0.0);
            ob.partial_cmp(&oa).unwrap_or(std::cmp::Ordering::Equal)
        });
    } else if sort_by == "views" {
        scored.sort_by_key(|b| std::cmp::Reverse(b.0.views.unwrap_or(0)));
    }

    let rows = {
        let saved_ids: std::collections::HashSet<i64> =
            sqlx::query_scalar::<_, i64>("SELECT ref_id FROM saved_items WHERE kind = 'viral' AND ref_id IS NOT NULL")
                .fetch_all(&st.pool)
                .await
                .unwrap_or_default()
                .into_iter()
                .collect();
        scored
        .iter()
        .map(|(v, s)| {
            let views = v.views.map(|n| n.to_string()).unwrap_or_else(|| "—".into());
            let out_badge = match video_outlier(v, &author_avgs, global_avg) {
                Some(x) if x >= 3.0 => format!(r#"<span class="tag done">{x:.1}x</span>"#),
                Some(x) => format!("{x:.1}x"),
                None => "—".into(),
            };
            let sc = s
                .map(|x| format!("<td>%{:.0}</td>", (x.max(0.0)) * 100.0))
                .unwrap_or_default();
            let title_disp = if v.title.trim().is_empty() {
                truncate(&v.url, 70)
            } else {
                truncate(&v.title, 90)
            };
            let prod_badge = if v.sells_product == 1 {
                r#" <span class="tag">Urun</span>"#
            } else {
                ""
            };
            let save_cell = if saved_ids.contains(&v.id) {
                r#" <a href="/koleksiyon" class="tag done" title="Koleksiyonda">Kaydedildi</a>"#.to_string()
            } else {
                format!(
                    r#" <form method="post" action="/kaydet" style="display:inline"><input type="hidden" name="kind" value="viral"><input type="hidden" name="ref_id" value="{id}"><input type="hidden" name="back" value="/viral?varyasyon_id={vid}"><button class="btn btn-ghost" type="submit" style="padding:2px 8px;font-size:.72rem" title="Koleksiyona kaydet">Kaydet</button></form>"#,
                    id = v.id,
                    vid = v.id
                )
            };
            format!(
                r#"<tr><td><a class="video-link" href="{url}" target="_blank">{title}</a>{prod_badge}<br><span class="muted">{author}</span></td><td>{platform}</td><td>{views}</td><td>{out_badge}</td><td>{niche}</td>{sc}<td><a href="/viral/{id}">Detay</a> · <a href="/viral?varyasyon_id={id}">Varyasyon</a>{save_cell}</td></tr>"#,
                url = ui::esc(&v.url),
                title = ui::esc(&title_disp),
                prod_badge = prod_badge,
                author = ui::esc(&v.author),
                platform = ui::esc(&v.platform),
                views = views,
                out_badge = out_badge,
                niche = ui::esc(&v.niche),
                id = v.id,
                sc = sc
            )
        })
        .collect::<Vec<_>>()
        .join("")
    };

    let mut msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_else(|| {
            if banner_note.is_empty() {
                String::new()
            } else {
                format!(r#"<div class="msg">{}</div>"#, ui::esc(&banner_note))
            }
        });
    if let Some(e) = db_warn {
        msg = format!(r#"<div class="err-box">Veritabanindan videolar okunamadi: {}</div>{}"#, ui::esc(&e), msg);
    }
    let sv = ui::esc(&search_q);
    let th = if is_semantic { "<th>Skor</th>" } else { "" };
    let clear = if !is_semantic
        && platform == "all"
        && days.is_none()
        && min_views.is_none()
        && min_outlier.is_none()
        && min_likes.is_none()
        && sort_by == "newest"
        && difficulty == "all"
        && !sells_only
    {
        String::new()
    } else {
        r#"<a class="btn btn-ghost" href="/viral">Temizle</a>"#.to_string()
    };
    let sel_plat = |p: &str| if platform == p { " selected" } else { "" };
    let sel_day = |d: i64| if days == Some(d) { " selected" } else { "" };
    let sel_diff = |d: &str| if difficulty == d { " selected" } else { "" };
    let sel_sort = |s: &str| if sort_by == s { " selected" } else { "" };
    let sel_mo = |v: f64| if min_outlier.map(|x| (x - v).abs() < 0.01).unwrap_or(false) { " selected" } else { "" };
    let mv_val = min_views.map(|v| v.to_string()).unwrap_or_default();
    let sel_ml = |v: i64| if min_likes == Some(v) { " selected" } else { "" };
    let sells_chk = if sells_only { " checked" } else { "" };

    let viral_banner = ui::persona_banner(
        "lara-scout.jpg",
        "Viral Analist · AI Keşif",
        "Lara trend ve yüksek outlier videoları tarıyor",
        "Semantik arama, outlier çarpanı ve ürün odaklı filtrelerle yeniden çekilecek en güçlü formatları bul.",
        "Bu hafta yeniden cekebilecegim en iyi 5 viral videoyu arsivden bul.",
    );

    let body = format!(
        r#"<h1>Viral Arşiv &amp; Derin Arama</h1>{viral_banner}{msg}
<form method="get" class="card">
<div style="display:flex;gap:10px;margin-bottom:10px"><input name="q" value="{sv}" placeholder="Super Search: anlamsal ara (hook, format, konu...)" style="flex:1"><button class="btn">Ara</button>{clear}</div>
<div class="filter-bar">
<select name="platform"><option value="all">Tum platformlar</option><option value="tiktok"{p_tt}>TikTok</option><option value="instagram"{p_ig}>Instagram</option></select>
<select name="days"><option value="">Tum zamanlar</option><option value="7"{d7}>Son 7 gun</option><option value="30"{d30}>Son 30 gun</option><option value="90"{d90}>Son 90 gun</option><option value="365"{d365}>Son 12 ay</option></select>
<select name="difficulty"><option value="all">Tum zorluklar</option><option value="kolay"{df_k}>Kolay</option><option value="orta"{df_o}>Orta</option><option value="zor"{df_z}>Zor</option></select>
<select name="sort"><option value="newest"{so_n}>En Yeni</option><option value="outlier"{so_o}>Outlier Carpanina Gore</option><option value="views"{so_v}>Izlenmeye Gore</option></select>
<select name="min_outlier"><option value="">Tum Outlier</option><option value="3"{mo3}>3x+ Outlier</option><option value="5"{mo5}>5x+ Outlier</option><option value="10"{mo10}>10x+ Outlier</option></select>
<input name="min_views" type="number" value="{mv_val}" placeholder="Min izlenme" style="width:130px">
<select name="min_likes"><option value="">Tum Begeni</option><option value="100"{ml100}>100+ Begeni</option><option value="500"{ml500}>500+ Begeni</option><option value="1000"{ml1000}>1.000+ Begeni</option><option value="10000"{ml10000}>10.000+ Begeni</option></select>
<label style="display:inline-flex;align-items:center;gap:6px;margin:0"><input type="checkbox" name="sells_product" value="1"{sells_chk} style="width:auto"> Sadece urun satan</label>
</div>
</form>
<form method="get" style="display:flex;gap:10px;margin-bottom:16px">
<input name="varyasyon_url" value="{vurl}" placeholder="Varyasyonlari Bul: ornek video URL'si veya konusu yapistir..." style="flex:1">
<button class="btn btn-ghost" type="submit">Varyasyonlari Bul</button>
</form>
<div class="grid2">
<div class="card"><h2>Tarama (ScrapeGraphAI)</h2><form method="post" action="/viral/scan">
<label>Ne tarayalim?</label><input name="query" required placeholder="Orn. yemek tarifi">
<label>Nis</label><input name="niche" placeholder="Orn. mutfak">
<div class="row"><button class="btn" type="submit">Tara</button></div></form></div>
<div class="card"><h2>Elle ekle</h2><form method="post" action="/viral/add">
<label>URL</label><input name="url" type="url" required placeholder="https://www.tiktok.com/...">
<label>Baslik</label><input name="title" placeholder="Video basligi">
<div class="grid2">
<div><label>Platform</label><input name="platform" placeholder="tiktok / instagram"></div>
<div><label>Nis</label><input name="niche" placeholder="Orn. e-ticaret"></div>
<div><label>Izlenme (opsiyonel)</label><input name="views" type="number" placeholder="120000"></div>
<div><label>Begeni (opsiyonel)</label><input name="likes" type="number" placeholder="8500"></div>
<div><label>Kanal Ort. Izlenme</label><input name="author_avg_views" type="number" placeholder="10000"></div>
</div>
<label>Hook (opsiyonel)</label><input name="hook" placeholder="Ilk 3 saniye kancasi">
<label style="display:inline-flex;align-items:center;gap:6px;margin-top:10px"><input type="checkbox" name="sells_product" value="1" style="width:auto"> Urun tanitiyor / satiyor</label>
<div class="row"><button class="btn btn-ghost" type="submit">Ekle</button></div></form></div>
</div>
<div class="table-wrap"><table><thead><tr><th>Video</th><th>Platform</th><th>Izlenme</th><th>Outlier</th><th>Nis</th>{th}<th>Islem</th></tr></thead><tbody>{rows}</tbody></table></div>"#,
        p_tt = sel_plat("tiktok"),
        p_ig = sel_plat("instagram"),
        d7 = sel_day(7),
        d30 = sel_day(30),
        d90 = sel_day(90),
        d365 = sel_day(365),
        df_k = sel_diff("kolay"),
        df_o = sel_diff("orta"),
        df_z = sel_diff("zor"),
        so_n = sel_sort("newest"),
        so_o = sel_sort("outlier"),
        so_v = sel_sort("views"),
        mo3 = sel_mo(3.0),
        mo5 = sel_mo(5.0),
        mo10 = sel_mo(10.0),
        ml100 = sel_ml(100),
        ml500 = sel_ml(500),
        ml1000 = sel_ml(1000),
        ml10000 = sel_ml(10000),
        vurl = ui::esc(&var_url),
    );
    Html(ui::page("Viral Arşiv", &body)).into_response()
}

// ---------- Kaydedilenler (Koleksiyon) ----------

#[derive(Deserialize)]
struct KaydetForm {
    kind: String,
    #[serde(default)]
    ref_id: Option<i64>,
    #[serde(default)]
    back: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    ad_id: Option<String>,
}

/// Formdan gelen `back` yalnizca site ici yol olabilir: `//host` ve `/\host`
/// protokol-goreli yonlendirme sayilir, disari cikar.
fn safe_back(raw: Option<&str>) -> String {
    raw.map(str::trim)
        .filter(|b| b.starts_with('/') && !b.starts_with("//") && !b.starts_with("/\\"))
        .map(str::to_string)
        .unwrap_or_else(|| "/koleksiyon".to_string())
}

fn back_with_msg(back: &str, msg: &str) -> String {
    let sep = if back.contains('?') { '&' } else { '?' };
    format!("{back}{sep}msg={}", urlencode(msg))
}

async fn kaydet(State(st): State<AppState>, Form(f): Form<KaydetForm>) -> Response {
    let kind = match f.kind.as_str() {
        "viral" | "carousel" | "rakip" | "reklam" => f.kind.clone(),
        _ => "serbest".to_string(),
    };
    let back = safe_back(f.back.as_deref());
    let note = f.note.as_deref().unwrap_or("").trim().to_string();

    if let Some(rid) = f.ref_id
        && saved::exists_for(&st.pool, &kind, rid).await
    {
        return Redirect::to(&back_with_msg(&back, "Zaten koleksiyonda.")).into_response();
    }

    // Viral için zengin özet payload'u oluştur.
    let payload = if kind == "viral" {
        match f.ref_id {
            Some(rid) => {
                sqlx::query_as::<_, (String, String, Option<i64>, String, String, String, Option<i64>)>(
                    "SELECT title, url, views, platform, author, niche, likes FROM videos WHERE id = ?",
                )
                .bind(rid)
                .fetch_optional(&st.pool)
                .await
                .ok()
                .flatten()
                .map(|(title, url, views, platform, author, niche, likes)| {
                    serde_json::json!({
                        "title": title, "url": url, "views": views,
                        "platform": platform, "author": author, "niche": niche, "likes": likes
                    })
                    .to_string()
                })
                .unwrap_or_else(|| "{}".into())
            }
            None => "{}".into(),
        }
    } else if kind == "carousel" {
        match f.ref_id {
            Some(rid) => sqlx::query_scalar::<_, String>("SELECT title FROM carousels WHERE id = ?")
                .bind(rid)
                .fetch_optional(&st.pool)
                .await
                .ok()
                .flatten()
                .map(|t| serde_json::json!({"title": t}).to_string())
                .unwrap_or_else(|| "{}".into()),
            None => "{}".into(),
        }
    } else {
        // Reklam / serbest: form alanlarından özet payload.
        serde_json::json!({
            "title": f.title.as_deref().unwrap_or("").trim(),
            "url": f.url.as_deref().unwrap_or("").trim(),
            "ad_id": f.ad_id.as_deref().unwrap_or("").trim(),
            "page": note
        })
        .to_string()
    };

    match saved::save(&st.pool, &kind, f.ref_id, &payload, &note).await {
        Ok(_) => Redirect::to(&back_with_msg(&back, "Koleksiyona kaydedildi.")).into_response(),
        Err(e) => {
            db_log("kaydet", &e);
            Redirect::to(&back_with_msg(&back, "Kaydedilemedi.")).into_response()
        }
    }
}

#[derive(Deserialize)]
struct KoleksiyonQuery {
    kind: Option<String>,
    msg: Option<String>,
}

fn saved_payload_field(payload: &str, key: &str) -> Option<String> {
    let v = serde_json::from_str::<serde_json::Value>(payload).ok()?;
    let val = v.get(key)?;
    val.as_str()
        .map(str::to_string)
        .or_else(|| val.as_i64().map(|n| n.to_string()))
        .or_else(|| val.as_f64().map(|n| format!("{}", n as i64)))
}

async fn koleksiyon_page(State(st): State<AppState>, Query(q): Query<KoleksiyonQuery>) -> Response {
    let kind = q
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .filter(|k| matches!(*k, "viral" | "carousel" | "rakip" | "reklam" | "serbest"));
    let items = saved::list(&st.pool, kind, 200)
        .await
        .unwrap_or_else(|e| {
            db_log("koleksiyon listesi", &e);
            Vec::new()
        });

    let kind_label = |k: &str| match k {
        "viral" => "Viral",
        "carousel" => "Carousel",
        "rakip" => "Rakip",
        "reklam" => "Reklam",
        _ => "Serbest",
    };

    let list = if items.is_empty() {
        r#"<p class="muted">Koleksiyon boş. Viral arşivdeki "Kaydet" butonlarıyla ya da carousel stüdyosundan buraya kayıt ekleyebilirsin.</p>"#.to_string()
    } else {
        items
            .iter()
            .map(|it| {
                let title = saved_payload_field(&it.payload, "title")
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| it.note.clone());
                let title = if title.trim().is_empty() {
                    format!("#{} kayıt", it.id)
                } else {
                    title
                };
                let url = saved_payload_field(&it.payload, "url");
                let meta = match it.kind.as_str() {
                    "viral" => {
                        let views = saved_payload_field(&it.payload, "views")
                            .filter(|v| v != "null")
                            .map(|v| format!("{v} izlenme"))
                            .unwrap_or_default();
                        let author = saved_payload_field(&it.payload, "author").unwrap_or_default();
                        [views, author].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
                    }
                    _ => String::new(),
                };
                let link = match (&url, it.kind.as_str()) {
                    (Some(u), _) if u.starts_with("http") => format!(r#" <a href="{u}" target="_blank" rel="noopener">Aç</a>"#, u = ui::esc(u)),
                    (_, "viral") if it.ref_id.is_some() => format!(r#" <a href="/viral/{}">Detay</a>"#, it.ref_id.unwrap()),
                    (_, "carousel") if it.ref_id.is_some() => format!(r#" <a href="/carousel/{}">Aç</a>"#, it.ref_id.unwrap()),
                    _ => String::new(),
                };
                format!(
                    r#"<div class="card" style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px">
<div style="min-width:0"><span class="tag">{kind}</span> <strong>{title}</strong>{link}<br><span class="muted">{meta} · {date}</span></div>
<form method="post" action="/koleksiyon/{id}/delete" onsubmit="return confirm('Silinsin mi?')"><button class="btn btn-danger" type="submit">Sil</button></form>
</div>"#,
                    kind = ui::esc(kind_label(&it.kind)),
                    title = ui::esc(&title),
                    link = link,
                    meta = ui::esc(&meta),
                    date = ui::esc(&it.created_at),
                    id = it.id
                )
            })
            .collect()
    };

    let filters: String = [
        ("", "Tümü"),
        ("viral", "Viral"),
        ("carousel", "Carousel"),
        ("rakip", "Rakip"),
        ("reklam", "Reklam"),
        ("serbest", "Serbest"),
    ]
    .iter()
    .map(|(k, label)| {
        let sel = if kind == Some(*k) { " selected" } else { "" };
        format!(r#"<option value="{k}"{sel}>{label}</option>"#)
    })
    .collect();

    let msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();

    let body = format!(
        r#"{msg}<h1>Koleksiyon</h1><p class="muted">Kaydettiğin viral videolar, carousel'ler ve notlar tek yerde.</p>
<div class="card">
<form method="get" class="row" style="margin-top:0">
<select name="kind">{filters}</select>
<button class="btn btn-ghost" type="submit">Filtrele</button>
<a class="btn btn-ghost" href="/viral">Viral Arşiv'e Dön</a>
</form>
</div>
{list}"#,
        msg = msg,
        filters = filters,
        list = list
    );
    Html(ui::page("Koleksiyon", &body)).into_response()
}

async fn koleksiyon_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let _ = saved::remove(&st.pool, id).await;
    Redirect::to("/koleksiyon?msg=Silindi.").into_response()
}

async fn search_scored(
    pool: &SqlitePool,
    query: &str,
    videos: Vec<Video>,
) -> Vec<(Video, Option<f32>)> {
    ensure_embeddings(pool, &videos).await;
    let qv = embed::embed(query);
    let mut res = Vec::new();
    for v in videos {
        let sim = sqlx::query_scalar::<_, Vec<u8>>(
            "SELECT vec FROM embeddings WHERE video_id = ?",
        )
        .bind(v.id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .map(|b| embed::cosine(&qv, &embed::from_bytes(&b)));
        res.push((v, sim));
    }
    res.sort_by(|a, b| {
        b.1.unwrap_or(-1.0)
            .partial_cmp(&a.1.unwrap_or(-1.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    res
}

async fn ensure_embeddings(pool: &SqlitePool, videos: &[Video]) {
    for v in videos {
        let exists: Option<i64> =
            sqlx::query_scalar("SELECT video_id FROM embeddings WHERE video_id = ?")
                .bind(v.id)
                .fetch_optional(pool)
                .await
                .ok()
                .flatten();
        if exists.is_none() {
            let text = format!("{} {} {} {} {}", v.title, v.hook, v.format, v.niche, v.author);
            let vec = embed::embed(&text);
            let _ = sqlx::query(
                "INSERT OR REPLACE INTO embeddings (video_id, dim, vec, provider) VALUES (?, ?, ?, 'local-v1')",
            )
            .bind(v.id)
            .bind(vec.len() as i64)
            .bind(embed::to_bytes(&vec))
            .execute(pool)
            .await;
        }
    }
}

fn video_to_json(v: &Video, score: Option<f32>, outlier_x: Option<f64>) -> serde_json::Value {
    serde_json::json!({
        "id": v.id,
        "platform": v.platform,
        "url": v.url,
        "title": v.title,
        "author": v.author,
        "views": v.views,
        "likes": v.likes,
        "author_avg_views": v.author_avg_views,
        "outlier_x": outlier_x,
        "hook": v.hook,
        "format": v.format,
        "niche": v.niche,
        "language": v.language,
        "difficulty": v.difficulty,
        "sells_product": v.sells_product == 1,
        "score": score
    })
}

pub async fn search_videos_filtered(
    pool: &SqlitePool,
    query: &str,
    platform: &str,
    min_views: Option<i64>,
    min_outlier: Option<f64>,
    sells_product: bool,
    limit: i64,
) -> Vec<serde_json::Value> {
    let videos = fetch_filtered_videos(pool, platform, None, min_views, "all", sells_product)
        .await
        .unwrap_or_else(|e| {
            db_log("filtreli arama", &e);
            Vec::new()
        });
    let (author_avgs, global_avg) = build_outlier_map(&videos);
    let take_n = limit.max(1) as usize;
    let pairs: Vec<(Video, Option<f32>)> = if query.trim().is_empty() {
        videos.into_iter().map(|v| (v, None)).collect()
    } else {
        search_scored(pool, query, videos).await
    };
    pairs
        .into_iter()
        .filter_map(|(v, sc)| {
            let ox = video_outlier(&v, &author_avgs, global_avg);
            if let Some(mo) = min_outlier
                && ox.unwrap_or(0.0) < mo
            {
                return None;
            }
            Some(video_to_json(&v, sc, ox))
        })
        .take(take_n)
        .collect()
}

async fn find_variation_videos(
    pool: &SqlitePool,
    video_id: Option<i64>,
    query_or_url: &str,
    limit: i64,
) -> Vec<(Video, Option<f32>)> {
    let mut seed = query_or_url.trim().to_string();
    if let Some(vid) = video_id {
        let sql = format!("SELECT {VIDEO_COLS} FROM videos WHERE id = ?");
        if let Ok(Some(v)) = sqlx::query_as::<_, Video>(&sql).bind(vid).fetch_optional(pool).await {
            seed = format!("{} {} {} {}", v.title, v.hook, v.format, v.niche);
        }
    }
    let videos = fetch_filtered_videos(pool, "all", None, None, "all", false)
        .await
        .unwrap_or_else(|e| {
            db_log("varyasyon arsivi", &e);
            Vec::new()
        });
    let filtered: Vec<Video> = videos
        .into_iter()
        .filter(|v| Some(v.id) != video_id)
        .collect();
    search_scored(pool, &seed, filtered)
        .await
        .into_iter()
        .take(limit.max(1) as usize)
        .collect()
}

pub async fn find_video_variations(
    pool: &SqlitePool,
    video_id: Option<i64>,
    query_or_url: &str,
    limit: i64,
) -> Vec<serde_json::Value> {
    let all = fetch_filtered_videos(pool, "all", None, None, "all", false)
        .await
        .unwrap_or_else(|e| {
            db_log("varyasyon ortalamalari", &e);
            Vec::new()
        });
    let (author_avgs, global_avg) = build_outlier_map(&all);
    find_variation_videos(pool, video_id, query_or_url, limit)
        .await
        .into_iter()
        .map(|(v, sc)| {
            let ox = video_outlier(&v, &author_avgs, global_avg);
            video_to_json(&v, sc, ox)
        })
        .collect()
}

async fn viral_scan(State(st): State<AppState>, Form(input): Form<ScanForm>) -> Response {
    match collect::search_viral(&st.pool, &input.query, &input.niche).await {
        Ok(videos) => {
            let mut added = 0usize;
            for v in videos {
                let r = sqlx::query(
                    "INSERT OR IGNORE INTO videos (platform, url, title, author, views, likes, author_avg_views, hook, format, niche, source) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
                )
                .bind(&v.platform)
                .bind(&v.url)
                .bind(&v.title)
                .bind(&v.author)
                .bind(v.views)
                .bind(v.likes)
                .bind(v.author_avg_views)
                .bind(&v.hook)
                .bind(&v.format)
                .bind(&v.niche)
                .bind(&v.source)
                .execute(&st.pool)
                .await;
                if let Ok(r) = r {
                    added += r.rows_affected() as usize;
                }
            }
            Redirect::to(&format!("/viral?msg={added}%20eklendi")).into_response()
        }
        Err(e) => Redirect::to(&format!("/viral?msg={}", urlencode(&e))).into_response(),
    }
}

async fn viral_add_manual(
    State(st): State<AppState>,
    Form(input): Form<ManualVideoForm>,
) -> Response {
    let url = input.url.trim();
    if url.is_empty() {
        return Redirect::to("/viral?msg=URL%20gerekli").into_response();
    }
    let pl: String = if input.platform.trim().is_empty() {
        if url.contains("tiktok") {
            "tiktok".into()
        } else if url.contains("instagram") {
            "instagram".into()
        } else {
            "diger".into()
        }
    } else {
        input.platform.trim().into()
    };
    let sells = if input.sells_product.as_deref() == Some("1") { 1i64 } else { 0i64 };
    let views = input.views.as_deref().and_then(|s| s.trim().parse::<i64>().ok());
    let likes = input.likes.as_deref().and_then(|s| s.trim().parse::<i64>().ok());
    let avg_views = input.author_avg_views.as_deref().and_then(|s| s.trim().parse::<i64>().ok());
    let r = sqlx::query(
        "INSERT OR IGNORE INTO videos (platform, url, title, author, views, likes, author_avg_views, hook, format, niche, sells_product, source) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'manual')",
    )
    .bind(&pl)
    .bind(url)
    .bind(input.title.trim())
    .bind(input.author.trim())
    .bind(views)
    .bind(likes)
    .bind(avg_views)
    .bind(input.hook.trim())
    .bind(input.format.trim())
    .bind(input.niche.trim())
    .bind(sells)
    .execute(&st.pool)
    .await;
    let msg = match r {
        Ok(res) if res.rows_affected() > 0 => "eklendi",
        Ok(_) => "zaten%20var",
        Err(_) => "eklenemedi",
    };
    Redirect::to(&format!("/viral?msg={msg}")).into_response()
}

async fn viral_detail(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<MsgQuery>,
) -> Response {
    let sql = format!("SELECT {VIDEO_COLS} FROM videos WHERE id = ?");
    let v = sqlx::query_as::<_, Video>(&sql)
        .bind(id)
        .fetch_optional(&st.pool)
        .await
        .ok()
        .flatten();
    let Some(v) = v else {
        return (StatusCode::NOT_FOUND, "Video bulunamadi").into_response();
    };
    let page_title = if v.title.trim().is_empty() {
        format!("Video #{}", v.id)
    } else {
        v.title.clone()
    };
    let msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();
    let analysis_block = if v.analysis_json.trim().is_empty() {
        String::new()
    } else {
        let parsed = serde_json::from_str::<serde_json::Value>(&v.analysis_json).ok();
        let summary = parsed
            .as_ref()
            .and_then(|j| j.get("summary").and_then(|s| s.as_str()).map(str::to_string))
            .unwrap_or_else(|| v.analysis_json.clone());
        let beats_html = parsed
            .as_ref()
            .and_then(|j| j.get("beats").and_then(|b| b.as_array()))
            .map(|arr| {
                arr.iter()
                    .map(|b| {
                        let t = b.get("time").and_then(|x| x.as_str()).unwrap_or("");
                        let lbl = b.get("label").and_then(|x| x.as_str()).unwrap_or("");
                        let det = b.get("detail").and_then(|x| x.as_str()).unwrap_or("");
                        format!(
                            r#"<div class="beat-row"><span class="tag">{}</span><div><strong>{}</strong><br><span class="muted">{}</span></div></div>"#,
                            ui::esc(t),
                            ui::esc(lbl),
                            ui::esc(det)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default();
        let estimated = parsed
            .as_ref()
            .and_then(|j| j.get("tahmini"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let estimate_note = if estimated {
            r#"<p class="muted" style="margin-top:10px">Not: Zaman damgalari TAHMİNİDİR — model videoyu izlemedi; yalnizca baslik, hook, format ve metriklerden uretilmistir.</p>"#
        } else {
            ""
        };
        format!(
            r#"<div class="card"><h3>Viral Analizi (Sahne Kirilimi)</h3><p>{}</p>{}{}</div>"#,
            ui::esc(&summary).replace('\n', "<br>"),
            beats_html,
            estimate_note
        )
    };
    let all_for_avg = fetch_filtered_videos(&st.pool, "all", None, None, "all", false)
        .await
        .unwrap_or_else(|e| {
            db_log("viral detay arsiv", &e);
            Vec::new()
        });
    let (author_avgs, global_avg) = build_outlier_map(&all_for_avg);
    let outlier_disp = video_outlier(&v, &author_avgs, global_avg)
        .map(|x| format!("{x:.1}x"))
        .unwrap_or_else(|| "—".into());

    let diff_disp = if v.difficulty.is_empty() { "—" } else { v.difficulty.as_str() };
    let lang_disp = if v.language.is_empty() { "—" } else { v.language.as_str() };
    let prod_disp = if v.sells_product == 1 { "Evet" } else { "Hayir" };

    let body = format!(
        r#"<p><a href="/viral" class="muted">&larr; Videolar</a></p><h1>{title}</h1>{msg}
<div class="card"><p><strong>Platform:</strong> {platform} &nbsp; <strong>Yazar:</strong> {author} &nbsp; <strong>Nis:</strong> {niche}</p>
<p><strong>Izlenme:</strong> {views} &nbsp; <strong>Begeni:</strong> {likes} &nbsp; <strong>Outlier:</strong> <span class="tag">{outlier_disp}</span> &nbsp; <strong>Zorluk:</strong> {diff_disp} &nbsp; <strong>Dil:</strong> {lang_disp} &nbsp; <strong>Urun:</strong> {prod_disp}</p>
<p class="muted">Tarih: {fetched}</p>
<p><a class="video-link" href="{url}" target="_blank">Videoyu ac &rarr;</a></p></div>
<div class="card"><p><strong>Hook:</strong> {hook}</p><p><strong>Format:</strong> {format}</p></div>
{analysis_block}
<div class="row">
<form class="inline" method="post" action="/viral/{id}/analyze"><button class="btn" type="submit">AI ile Analiz Et</button></form>
<a class="btn btn-ghost" href="/senaryo?video_id={id}">Bu videodan senaryo uret &rarr;</a>
<a class="btn btn-ghost" href="/viral?varyasyon_id={id}">Benzer Varyasyonlari Bul &rarr;</a>
<form class="inline" method="post" action="/viral/{id}/delete" onsubmit="return confirm('Videoyu silmek istedigine emin misin?')"><button class="btn btn-ghost danger">Sil</button></form>
</div>"#,
        title = ui::esc(&page_title),
        msg = msg,
        platform = ui::esc(&v.platform),
        author = if v.author.is_empty() { "—".into() } else { ui::esc(&v.author) },
        niche = if v.niche.is_empty() { "—".into() } else { ui::esc(&v.niche) },
        views = v.views.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
        likes = v.likes.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
        diff_disp = ui::esc(diff_disp),
        lang_disp = ui::esc(lang_disp),
        prod_disp = prod_disp,
        fetched = ui::esc(&v.fetched_at),
        url = ui::esc(&v.url),
        hook = if v.hook.is_empty() {
            "<span class=\"muted\">Analiz edilmedi</span>".into()
        } else {
            ui::esc(&v.hook)
        },
        format = if v.format.is_empty() {
            "<span class=\"muted\">Analiz edilmedi</span>".into()
        } else {
            ui::esc(&v.format)
        },
        analysis_block = analysis_block,
        id = v.id
    );
    Html(ui::page(&page_title, &body)).into_response()
}

async fn viral_analyze(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    match analyze_video_by_id(&st.pool, id).await {
        Ok(_) => Redirect::to(&format!("/viral/{id}?msg=Analiz%20tamamlandi")).into_response(),
        Err(e) => Redirect::to(&format!("/viral/{id}?msg={}", urlencode(&e))).into_response(),
    }
}

pub async fn analyze_video_by_id(pool: &SqlitePool, id: i64) -> Result<String, String> {
    let sql = format!("SELECT {VIDEO_COLS} FROM videos WHERE id = ?");
    let v = sqlx::query_as::<_, Video>(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Video bulunamadi".to_string())?;

    let system = "Sen viral kisa video analistisin. ONEMLI: Videoyu GORMEZ ve DINLEMEZSIN; elindeki tek veri baslik, hook, format, nis ve metriklerdir. Zaman damgali sahne kirilimi URETEMEZSIN; yalnizca bu sinirli bilgiden yola cikan TAHMINI bir kurgu onerisi yazabilirsin. JSON'da \"tahmini\": true alanini MUTLAKA koy ve beats zaman damgalarinin tahmini oldugunu asla unutma. Sadece gecerli JSON nesnesi don, baska metin yazma: {\"hook\":\"...\",\"format\":\"...\",\"niche\":\"...\",\"language\":\"tr\",\"difficulty\":\"kolay|orta|zor\",\"sells_product\":false,\"tahmini\":true,\"beats\":[{\"time\":\"0:00 (tahmini)\",\"label\":\"Hook\",\"detail\":\"...\"},{\"time\":\"0:03 (tahmini)\",\"label\":\"Sorun / Gerilim\",\"detail\":\"...\"},{\"time\":\"0:08 (tahmini)\",\"label\":\"Yeniden Kanca\",\"detail\":\"...\"},{\"time\":\"0:14 (tahmini)\",\"label\":\"Kanit / Sonuc\",\"detail\":\"...\"}],\"summary\":\"...\"}. Turkce yaz.";
    let user = format!(
        "Platform: {}\nURL: {}\nBaslik: {}\nYazar: {}\nMevcut Hook: {}\nMevcut Format: {}\nMevcut Nis: {}\nIzlenme: {:?} Begeni: {:?}\nTranskript/video icerigi: YOK (model videoyu izlemedi; tum cikarim tahmimidir)",
        v.platform, v.url, v.title, v.author, v.hook, v.format, v.niche, v.views, v.likes
    );
    let llm = llm::Llm::resolve(pool).await?;
    let raw = llm.complete(system, &user, 900).await?;

    let parsed: serde_json::Value = raw
        .find('{')
        .zip(raw.rfind('}'))
        .and_then(|(s, e)| serde_json::from_str(&raw[s..=e]).ok())
        .unwrap_or_else(|| serde_json::json!({ "summary": raw }));

    let hook = parsed
        .get("hook")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&v.hook)
        .to_string();
    let format = parsed
        .get("format")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&v.format)
        .to_string();
    let niche = parsed
        .get("niche")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&v.niche)
        .to_string();
    let language = parsed
        .get("language")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&v.language)
        .to_string();
    let difficulty = parsed
        .get("difficulty")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&v.difficulty)
        .to_string();
    let sells = parsed
        .get("sells_product")
        .and_then(|x| x.as_bool())
        .map(|b| if b { 1i64 } else { 0i64 })
        .unwrap_or(v.sells_product);

    let json_str = serde_json::to_string_pretty(&parsed).unwrap_or(raw);

    sqlx::query(
        "UPDATE videos SET hook = ?, format = ?, niche = ?, language = ?, difficulty = ?, sells_product = ?, analysis_json = ? WHERE id = ?",
    )
    .bind(&hook)
    .bind(&format)
    .bind(&niche)
    .bind(&language)
    .bind(&difficulty)
    .bind(sells)
    .bind(&json_str)
    .bind(id)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;

    let _ = sqlx::query("DELETE FROM embeddings WHERE video_id = ?")
        .bind(id)
        .execute(pool)
        .await;

    Ok(json_str)
}

async fn viral_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    if let Err(e) = sqlx::query("DELETE FROM embeddings WHERE video_id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        db_log("embedding sil", &e);
    }
    if let Err(e) = sqlx::query("DELETE FROM videos WHERE id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        db_log("video sil", &e);
    }
    Redirect::to("/viral").into_response()
}

// ---------- Senaryo Atolyesi ----------
#[derive(sqlx::FromRow)]
struct ScriptRow {
    id: i64,
    #[allow(dead_code)]
    project_id: i64,
    title: String,
    body: String,
    score_json: String,
    created_at: String,
}

#[derive(Deserialize)]
struct SenaryoQuery {
    video_id: Option<i64>,
    msg: Option<String>,
}

#[derive(Deserialize)]
struct SenaryoForm {
    project_id: i64,
    #[serde(default)]
    video_id: Option<String>,
    #[serde(default)]
    structure: String,
    #[serde(default)]
    brief: String,
}

const VIRAL_STRUCTURES: &[&str] = &[
    "[Sayi] adimda [Sonuc]",
    "En sik yapilan 3 hata",
    "Oncesi -> Sonrasi donusum",
    "Ucuz vs. Pahali / Kontrast",
    "Keske daha once bilseydim",
    "Izleyici yorumuna yanit",
    "Semptom ve gercek neden",
    "30 gunluk meydan okuma",
];

async fn senaryo_page(State(st): State<AppState>, Query(q): Query<SenaryoQuery>) -> Response {
    let mut senaryo_db_warn: Option<String> = None;
    let mut note = |e: sqlx::Error| {
        db_log("senaryo listesi", &e);
        if senaryo_db_warn.is_none() {
            senaryo_db_warn = Some(e.to_string());
        }
    };
    let projects = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, name FROM projects ORDER BY name",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        note(e);
        Vec::new()
    });
    let videos = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, title FROM videos ORDER BY fetched_at DESC LIMIT 100",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        note(e);
        Vec::new()
    });
    let scripts = sqlx::query_as::<_, ScriptRow>(
        "SELECT id, project_id, title, body, score_json, created_at FROM scripts ORDER BY id DESC LIMIT 50",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        note(e);
        Vec::new()
    });

    let proj_opts = projects
        .iter()
        .map(|(id, n)| format!(r#"<option value="{id}">{}</option>"#, ui::esc(n)))
        .collect::<Vec<_>>()
        .join("");
    let vid_opts = videos
        .iter()
        .map(|(id, t)| {
            let sel = if q.video_id == Some(*id) {
                " selected"
            } else {
                ""
            };
            let label = if t.trim().is_empty() {
                format!("Video #{id}")
            } else {
                truncate(t, 80)
            };
            format!(r#"<option value="{id}"{sel}>{}</option>"#, ui::esc(&label))
        })
        .collect::<Vec<_>>()
        .join("");
    let list = if scripts.is_empty() {
        r#"<p class="muted">Senaryo yok.</p>"#.into()
    } else {
        scripts
            .iter()
            .map(|s| {
                format!(
                    r#"<a class="project-link" href="/senaryo/{id}"><div class="card"><strong>{title}</strong><div class="muted" style="margin-top:4px;font-size:.85rem">{date}</div></div></a>"#,
                    id = s.id,
                    title = ui::esc(&s.title),
                    date = ui::esc(&s.created_at)
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };
    let mut msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();
    if let Some(e) = senaryo_db_warn {
        msg = format!(r#"<div class="err-box">Veritabanindan veriler okunamadi: {}</div>{}"#, ui::esc(&e), msg);
    }

    let struct_opts = VIRAL_STRUCTURES
        .iter()
        .map(|s| format!(r#"<option value="{0}">{0}</option>"#, ui::esc(s)))
        .collect::<Vec<_>>()
        .join("");

    let senaryo_banner = ui::persona_banner(
        "lara-main.jpg",
        "Baş Senarist · AI Hikâye & Hook",
        "Marka hafızana ve viral yapılara göre çekime hazır senaryo",
        "Kanıtlanmış hook kalıplarıyla ilk 3 saniyede kaydırmayı durdur, sonra Viral Skor ile A/B testi yap.",
        "Projelerimi kontrol et ve en uygun viral ornekten 30 saniyelik senaryo yaz.",
    );

    let body = if projects.is_empty() {
        format!(
            r#"<h1>Senaryo Atölyesi</h1>{senaryo_banner}{msg}<div class="msg">Once proje ekle: <a href="/projects/new">Yeni proje</a></div>"#
        )
    } else {
        format!(
            r#"<h1>Senaryo Atölyesi</h1>{senaryo_banner}{msg}
<form method="post" action="/senaryo/generate" class="card">
<label>Proje</label><select name="project_id">{proj_opts}</select>
<label>Referans video (opsiyonel)</label><select name="video_id"><option value="">— referanssiz —</option>{vid_opts}</select>
<label>Kanitlanmis Viral Yapi (opsiyonel)</label><select name="structure"><option value="">— serbest yapi —</option>{struct_opts}</select>
<label>Brief</label><textarea id="briefBox" name="brief" placeholder="30 sn, samimi, fiyat vurgusu"></textarea>
<div class="row">
<button class="btn" type="submit">Uret</button>
<button class="btn btn-ghost" type="button" onclick="startDictation('briefBox')">Dikte Et</button>
</div></form>
<script>function startDictation(id){{const SR=window.SpeechRecognition||window.webkitSpeechRecognition;if(!SR){{alert('Tarayici sesli dikteyi desteklemiyor.');return;}}const r=new SR();r.lang='tr-TR';r.onresult=e=>{{const el=document.getElementById(id);el.value=(el.value?el.value+' ':'')+e.results[0][0].transcript;}};r.start();}}</script>
<h2>Senaryolar</h2>{list}"#,
            msg = msg,
            proj_opts = proj_opts,
            vid_opts = vid_opts,
            struct_opts = struct_opts,
            list = list
        )
    };
    Html(ui::page("Senaryo Atölyesi", &body)).into_response()
}

async fn senaryo_generate(State(st): State<AppState>, Form(input): Form<SenaryoForm>) -> Response {
    let vid = input
        .video_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse().ok());
    match generate_script(&st.pool, input.project_id, vid, &input.structure, &input.brief).await {
        Ok((id, _)) => Redirect::to(&format!("/senaryo/{id}")).into_response(),
        Err(e) => Redirect::to(&format!("/senaryo?msg={}", urlencode(&e))).into_response(),
    }
}

async fn senaryo_detail(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<AyarlarQuery>,
) -> Response {
    let s = match sqlx::query_as::<_, ScriptRow>(
        "SELECT id, project_id, title, body, score_json, created_at FROM scripts WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await
    {
        Ok(s) => s,
        Err(e) => {
            db_log("senaryo detay", &e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Veritabani hatasi").into_response();
        }
    };
    let Some(s) = s else {
        return (StatusCode::NOT_FOUND, "Senaryo bulunamadi").into_response();
    };
    let msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();

    let score_block = if s.score_json.trim().is_empty() {
        String::new()
    } else if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s.score_json) {
        let ov = v.get("overall_score").and_then(|x| x.as_i64()).unwrap_or(0);
        let hs = v.get("hook_score").and_then(|x| x.as_i64()).unwrap_or(0);
        let ps = v.get("pacing_score").and_then(|x| x.as_i64()).unwrap_or(0);
        let cs = v.get("cta_score").and_then(|x| x.as_i64()).unwrap_or(0);
        let verdict = v.get("verdict").and_then(|x| x.as_str()).unwrap_or("");
        let fixes = v
            .get("fixes")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|i| i.as_str())
                    .map(|f| format!("<li>{}</li>", ui::esc(f)))
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default();
        let hooks_html = v
            .get("ab_hooks")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|item| {
                        let lbl = item.get("label").and_then(|x| x.as_str()).unwrap_or("Hook");
                        let hk = item.get("hook").and_then(|x| x.as_str()).unwrap_or("");
                        let lift = item.get("predicted_lift").and_then(|x| x.as_str()).unwrap_or("");
                        format!(
                            r#"<div class="beat-row" style="justify-content:space-between;align-items:center;flex-wrap:wrap">
<div><span class="tag">{lbl}</span> <span class="tag done">{lift}</span><br><strong>{hk}</strong></div>
<a class="btn btn-ghost" href="/kurgu?script_id={id}&hook={enc}">Bu Hook ile Kurguya Gonder &rarr;</a>
</div>"#,
                            lbl = ui::esc(lbl),
                            lift = ui::esc(lift),
                            hk = ui::esc(hk),
                            id = s.id,
                            enc = urlencode(hk)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default();

        format!(
            r#"<div class="card">
<h2>Viral Skor &amp; A/B Hook Testi</h2>
<div class="stats-grid">
<div class="stat"><strong>{ov}/100</strong><span>Genel Skor</span></div>
<div class="stat"><strong>{hs}/100</strong><span>Hook</span></div>
<div class="stat"><strong>{ps}/100</strong><span>Akis</span></div>
<div class="stat"><strong>{cs}/100</strong><span>CTA</span></div>
</div>
<p>{verdict}</p>
<ul>{fixes}</ul>
<h3>3 Alternatif A/B Hook</h3>
{hooks_html}
</div>"#,
            verdict = ui::esc(verdict)
        )
    } else {
        format!(r#"<div class="card"><pre class="script-body">{}</pre></div>"#, ui::esc(&s.score_json))
    };

    let body = format!(
        r#"<p><a href="/senaryo" class="muted">&larr; Senaryolar</a></p><h1>{title}</h1><p class="muted">{date}</p>{msg}
<div class="card"><pre class="script-body">{body}</pre></div>
{score_block}
<div class="row">
<form class="inline" method="post" action="/senaryo/{id}/score"><button class="btn" type="submit">Viral Skor &amp; 3 A/B Hook Test Et</button></form>
<a class="btn btn-ghost" href="/senaryo/{id}/teleprompter">Teleprompter'i Ac &rarr;</a>
<a class="btn btn-ghost" href="/kurgu?script_id={id}">Kurgu Stüdyosu'nda kullan &rarr;</a>
<form class="inline" method="post" action="/senaryo/{id}/delete" onsubmit="return confirm('Senaryoyu silmek istedigine emin misin?')"><button class="btn btn-ghost danger">Sil</button></form>
</div>"#,
        title = ui::esc(&s.title),
        date = ui::esc(&s.created_at),
        msg = msg,
        body = ui::esc(&s.body),
        score_block = score_block,
        id = s.id
    );
    Html(ui::page(&s.title, &body)).into_response()
}

async fn senaryo_score(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    match score_script_draft(&st.pool, Some(id), None, "").await {
        Ok(_) => Redirect::to(&format!("/senaryo/{id}?msg=Viral%20skor%20ve%20A%2FB%20hooklar%20hazir")).into_response(),
        Err(e) => Redirect::to(&format!("/senaryo/{id}?msg={}", urlencode(&e))).into_response(),
    }
}

pub async fn score_script_draft(
    pool: &SqlitePool,
    script_id: Option<i64>,
    project_id: Option<i64>,
    draft_override: &str,
) -> Result<String, String> {
    let (body, pid_opt) = if let Some(sid) = script_id {
        let row = sqlx::query_as::<_, (i64, String)>(
            "SELECT project_id, body FROM scripts WHERE id = ?",
        )
        .bind(sid)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Senaryo bulunamadi".to_string())?;
        (row.1, Some(row.0))
    } else if !draft_override.trim().is_empty() {
        (draft_override.trim().to_string(), project_id)
    } else {
        return Err("script_id veya draft_text gerekli".into());
    };

    let proj_ctx = if let Some(pid) = pid_opt {
        sqlx::query_as::<_, (String, String, String, String)>(
            "SELECT name, niche, brand_style, memory_notes FROM projects WHERE id = ?",
        )
        .bind(pid)
        .fetch_optional(pool)
        .await
        .unwrap_or_else(|e| {
            db_log("skor proje baglami", &e);
            None
        })
        .map(|(n, ni, st, mem)| format!("Proje: {n} | Nis: {ni} | Stil: {st} | Hafiza: {mem}"))
        .unwrap_or_default()
    } else {
        String::new()
    };

    let top_hooks = sqlx::query_as::<_, (String, String, Option<i64>)>(
        "SELECT hook, format, views FROM videos WHERE hook != '' ORDER BY COALESCE(views,0) DESC LIMIT 10",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_else(|e| {
        db_log("top hooklar", &e);
        Vec::new()
    })
    .into_iter()
    .map(|(h, f, v)| format!("- [{f} | {:?} izlenme] {h}", v))
    .collect::<Vec<_>>()
    .join("\n");

    let system = "Sen viral kisa video performans analistisin. Verilen senaryoyu cekim oncesi 0-100 arasi puanla ve 3 farkli A/B hook alternatifi uret. Sadece gecerli JSON don, baska metin yazma: {\"overall_score\":85,\"hook_score\":80,\"pacing_score\":88,\"cta_score\":84,\"verdict\":\"...\",\"fixes\":[\"...\"],\"ab_hooks\":[{\"label\":\"A — Merak\",\"hook\":\"...\",\"predicted_lift\":\"+%20\"},{\"label\":\"B — Hata/Karsit\",\"hook\":\"...\",\"predicted_lift\":\"+%25\"},{\"label\":\"C — Kanit/Sayi\",\"hook\":\"...\",\"predicted_lift\":\"+%15\"}]}. Turkce yaz.";
    let user = format!("{proj_ctx}\n\nSenaryo:\n{body}\n\nArsivdeki Basarili Ornekler:\n{top_hooks}");
    let llm = llm::Llm::resolve(pool).await?;
    let raw = llm.complete(system, &user, 1000).await?;

    let parsed: serde_json::Value = raw
        .find('{')
        .zip(raw.rfind('}'))
        .and_then(|(s, e)| serde_json::from_str(&raw[s..=e]).ok())
        .unwrap_or_else(|| serde_json::json!({ "verdict": raw }));
    let json_str = serde_json::to_string_pretty(&parsed).unwrap_or(raw);

    if let Some(sid) = script_id {
        sqlx::query("UPDATE scripts SET score_json = ? WHERE id = ?")
            .bind(&json_str)
            .bind(sid)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(json_str)
}

async fn senaryo_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    if let Err(e) = sqlx::query("DELETE FROM scripts WHERE id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        db_log("senaryo sil", &e);
    }
    Redirect::to("/senaryo").into_response()
}

pub async fn generate_script(
    pool: &SqlitePool,
    pid: i64,
    vid: Option<i64>,
    structure: &str,
    brief: &str,
) -> Result<(i64, String), String> {
    let proj = sqlx::query_as::<_, (String, String, String, String, String)>(
        "SELECT name, product_desc, niche, brand_style, memory_notes FROM projects WHERE id = ?",
    )
    .bind(pid)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Proje bulunamadi".to_string())?;

    let vctx = if let Some(v) = vid {
        sqlx::query_as::<_, (String, String, String, String)>(
            "SELECT title, hook, format, url FROM videos WHERE id = ?",
        )
        .bind(v)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?
        .map(|(t, h, f, u)| {
            format!("\nReferans Video:\n- Baslik: {t}\n- Hook: {h}\n- Format: {f}\n- URL: {u}")
        })
        .unwrap_or_default()
    } else {
        String::new()
    };

    let system = "Sen TikTok/Instagram Reels senaristisin. Turkce, dogal ve enerjik yaz. Ciktida su basliklari ayri satirlarda kullan:\nBASLIK:\nHOOK:\nGOVDE:\nCTA:";
    let niche_disp = if proj.2.trim().is_empty() { "belirtilmedi" } else { proj.2.trim() };
    let style_block = if proj.3.trim().is_empty() { String::new() } else { format!("\nMarka Stili/Tonu: {}", proj.3.trim()) };
    let mem_block = if proj.4.trim().is_empty() { String::new() } else { format!("\nMarka Hafizasi: {}", proj.4.trim()) };
    let struct_block = if structure.trim().is_empty() { String::new() } else { format!("\nIstenen Viral Yapi: {}", structure.trim()) };
    let brief_block = if brief.trim().is_empty() { String::new() } else { format!("\nEk Yonlendirme: {}", brief.trim()) };

    let user = format!(
        "Proje: {}\nNis: {}\nUrun/Marka: {}{}{}{}{}{}\n\n30-45 saniyelik cekime hazir bir video senaryosu yaz.",
        proj.0, niche_disp, proj.1, style_block, mem_block, vctx, struct_block, brief_block
    );

    let llm = llm::Llm::resolve(pool).await?;
    let body = llm.complete(system, &user, 1500).await?;

    let title: String = body
        .lines()
        .find(|l| {
            let up = l.trim().to_uppercase();
            up.starts_with("BASLIK:") || up.starts_with("BAŞLIK:")
        })
        .and_then(|l| l.split_once(':').map(|x| x.1.trim().to_string()))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| format!("Senaryo — {}", proj.0));

    let id = sqlx::query(
        "INSERT INTO scripts (project_id, video_id, structure, title, body) VALUES (?,?,?,?,?)",
    )
    .bind(pid)
    .bind(vid)
    .bind(structure.trim())
    .bind(&title)
    .bind(&body)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?
    .last_insert_rowid();

    Ok((id, body))
}

fn parse_script_sections(body: &str) -> (String, String, String) {
    let mut section = "";
    let mut hook_lines = Vec::new();
    let mut body_lines = Vec::new();
    let mut cta_lines = Vec::new();

    for raw_line in body.lines() {
        let trimmed = raw_line.trim();
        let upper = trimmed.to_uppercase();
        if let Some(rest) = strip_section_prefix(trimmed, &upper, &["BASLIK:", "BAŞLIK:"]) {
            section = "title";
            let _ = rest;
            continue;
        }
        if let Some(rest) = strip_section_prefix(trimmed, &upper, &["HOOK:"]) {
            section = "hook";
            if !rest.is_empty() {
                hook_lines.push(rest.to_string());
            }
            continue;
        }
        if let Some(rest) = strip_section_prefix(trimmed, &upper, &["GOVDE:", "GÖVDE:"]) {
            section = "body";
            if !rest.is_empty() {
                body_lines.push(rest.to_string());
            }
            continue;
        }
        if let Some(rest) = strip_section_prefix(trimmed, &upper, &["CTA:"]) {
            section = "cta";
            if !rest.is_empty() {
                cta_lines.push(rest.to_string());
            }
            continue;
        }

        match section {
            "hook" if !trimmed.is_empty() => hook_lines.push(trimmed.to_string()),
            "body" if !trimmed.is_empty() => body_lines.push(trimmed.to_string()),
            "cta" if !trimmed.is_empty() => cta_lines.push(trimmed.to_string()),
            _ => {}
        }
    }

    (
        hook_lines.join(" "),
        body_lines.join("\n"),
        cta_lines.join(" "),
    )
}

fn strip_section_prefix<'a>(
    original: &'a str,
    upper: &str,
    prefixes: &[&str],
) -> Option<&'a str> {
    for p in prefixes {
        if upper.starts_with(p)
            && let Some((_, rest)) = original.split_once(':')
        {
            return Some(rest.trim());
        }
    }
    None
}

// ---------- Lara Asistan ----------
#[derive(sqlx::FromRow)]
struct ChatMessage {
    role: String,
    content: String,
    attachment: Option<String>,
    #[allow(dead_code)]
    created_at: String,
}

#[derive(Deserialize)]
struct AsistanQuery {
    prompt: Option<String>,
}

const ASISTAN_JS: &str = r#"<script>
function usePrompt(t){const el=document.getElementById('chatInput');el.value=t;el.focus();}
function selectPersona(btn,t){
  document.querySelectorAll('.persona-card').forEach(c=>c.classList.remove('active'));
  btn.classList.add('active');
  usePrompt(t);
}
function dictateChat(){
  const SR=window.SpeechRecognition||window.webkitSpeechRecognition;
  if(!SR){alert('Tarayici sesli dikteyi desteklemiyor.');return;}
  const r=new SR();r.lang='tr-TR';
  r.onresult=e=>{document.getElementById('chatInput').value=e.results[0][0].transcript;};
  r.start();
}
function attachmentChanged(){
  const f=document.getElementById('chatFile'), c=document.getElementById('attachName');
  if(!f||!c)return;
  if(f.files&&f.files[0]){
    const kb=Math.max(1,Math.round(f.files[0].size/1024));
    c.textContent=f.files[0].name+' ('+kb+' KB) ✕';
    c.hidden=false;
    c.onclick=()=>{f.value='';c.hidden=true;};
    document.getElementById('chatInput').required=false;
  }else{c.hidden=true;}
}
</script>"#;

async fn asistan_page(State(st): State<AppState>, Query(q): Query<AsistanQuery>) -> Response {
    let msgs = sqlx::query_as::<_, ChatMessage>(
        "SELECT role, content, attachment, created_at FROM messages ORDER BY id DESC LIMIT 40",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("asistan mesajlari", &e);
        Vec::new()
    });
    let mut ordered = msgs;
    ordered.reverse();
    let bubbles = if ordered.is_empty() {
        r#"<div class="msg-row ai">
  <img class="msg-avatar" src="/assets/lara-director.jpg" alt="Lara">
  <div class="bubble bubble-ai"><div class="bubble-sender">Lara · AI Stüdyo Direktörü</div>Merhaba! Viral arşivde video arayabilir, rakiplerini analiz edebilir, projelerine özel senaryolar yazabilir ve 9:16 kurguları başlatabilirim.</div>
</div>"#
            .into()
    } else {
        ordered
            .iter()
            .map(|m| {
                let text = ui::esc(&m.content).replace('\n', "<br>");
                let img = m
                    .attachment
                    .as_deref()
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .map(|a| {
                        let name = a.rsplit(['/', '\\']).next().unwrap_or(a);
                        let name = ui::esc(name);
                        format!(r#"<a href="/files/uploads/{name}" target="_blank" rel="noopener"><img class="msg-attachment" src="/files/uploads/{name}" alt="Ek" loading="lazy"></a>"#)
                    })
                    .unwrap_or_default();
                if m.role == "user" {
                    format!(
                        r#"<div class="msg-row user"><div class="bubble bubble-user">{img}{text}</div></div>"#
                    )
                } else {
                    format!(
                        r#"<div class="msg-row ai"><img class="msg-avatar" src="/assets/lara-director.jpg" alt="Lara"><div class="bubble bubble-ai"><div class="bubble-sender">Lara · AI Stüdyo Direktörü</div>{img}{text}</div></div>"#
                    )
                }
            })
            .collect::<Vec<_>>()
            .join("")
    };
    let key_miss = std::env::var("ANTHROPIC_API_KEY")
        .map(|k| k.trim().is_empty())
        .unwrap_or(true)
        && sqlx::query_scalar::<_, String>(
            "SELECT value FROM settings WHERE key = 'anthropic_api_key'",
        )
        .fetch_optional(&st.pool)
        .await
        .ok()
        .flatten()
        .map(|v| v.trim().is_empty())
        .unwrap_or(true);
    let warn = if key_miss {
        r#"<div class="msg">Anthropic API anahtari yok. <a href="/ayarlar" class="video-link">Ayarlar</a> sayfasindan ekleyebilirsin.</div>"#
            .into()
    } else {
        String::new()
    };
    let quick_prompts = [
        ("Yeniden cekilecek videolar bul", "Bu hafta yeniden cekebilecegim en iyi 5 viral videoyu arsivden bul."),
        ("Instagram ve TikTok'ta neler is yapiyor", "Arsivdeki en yuksek izlenmeli TikTok ve Instagram videolarini ozetle."),
        ("Nisimin formatlari", "Projelerimi listele ve nisime en uygun viral video formatlarini cikar."),
        ("Kaydirmayi durduran Hook'lar", "Projelerime ozel ilk 3 saniyelik 5 hook oner."),
        ("Senaryo yaz", "Projelerimi kontrol et ve en uygun viral ornekten 30 saniyelik senaryo yaz."),
        ("Rakipleri tara", "Takip ettigim rakipleri kontrol et ve yeni viral videolari ozetle."),
        ("Hesaplar ve araclar", "get_help aracini cagirip neler yapabilecegimizi ozetle."),
    ];
    let pills = quick_prompts
        .iter()
        .map(|(lbl, pr)| {
            format!(
                r#"<button class="pill" type="button" onclick="usePrompt('{}')">{}</button>"#,
                ui::esc(pr),
                ui::esc(lbl)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");

    let prefill = ui::esc(q.prompt.as_deref().unwrap_or(""));

    let persona_cards = r#"<div class="persona-grid">
  <button type="button" class="persona-card active" onclick="selectPersona(this, 'Projelerimi incele ve bugun cekmem gereken en yuksek potansiyelli videoyu sec.')">
    <img src="/assets/lara-director.jpg" alt="Direktör">
    <div><strong>Baş Direktör</strong><span>Stüdyo &amp; Akış</span></div>
  </button>
  <button type="button" class="persona-card" onclick="selectPersona(this, 'Arsivdeki ve rakiplerdeki en yuksek outlier carpanli viral videolari analiz et.')">
    <img src="/assets/lara-scout.jpg" alt="Analist">
    <div><strong>Viral Analist</strong><span>Trend &amp; Rakip</span></div>
  </button>
  <button type="button" class="persona-card" onclick="selectPersona(this, 'Marka stilime uygun ilk 3 saniyesi cok guclu 3 hook ve 30 sn senaryo yaz.')">
    <img src="/assets/lara-main.jpg" alt="Senarist">
    <div><strong>Baş Senarist</strong><span>Hook &amp; Senaryo</span></div>
  </button>
  <button type="button" class="persona-card" onclick="selectPersona(this, 'Elimdeki ham video ve senaryo icin 9:16 kurgu, jump-cut ve paylasim akisini hazirla.')">
    <img src="/assets/lara-editor.jpg" alt="Kurgu Şefi">
    <div><strong>Kurgu Şefi</strong><span>9:16 FFmpeg &amp; Yayın</span></div>
  </button>
</div>"#;

    let body = format!(
        r#"<h1>Lara AI Asistan</h1><p class="muted">Uzman modunu seç, sesli dikte et veya doğrudan Lara'ya görev ver</p>{warn}{persona_cards}
<div style="display:flex;flex-wrap:wrap;gap:6px;margin-bottom:12px">{pills}</div>
<div class="chat card">{bubbles}</div>
<form method="post" action="/asistan/send" enctype="multipart/form-data" class="chat-form"><input id="chatInput" name="text" value="{prefill}" placeholder="Lara'ya mesaj yaz..." style="flex:1"><input id="chatFile" name="attachment" type="file" accept="image/*" hidden onchange="attachmentChanged()"><span id="attachName" class="attach-chip" hidden></span><button class="btn btn-ghost" type="button" onclick="document.getElementById('chatFile').click()" title="Görsel ekle">Görsel</button><button class="btn btn-ghost" type="button" onclick="dictateChat()">Dikte</button><button class="btn" type="submit">Gönder</button></form>
<form method="post" action="/asistan/clear" style="margin-top:10px"><button class="btn btn-ghost danger">Sohbeti Temizle</button></form>
{ASISTAN_JS}"#
    );
    Html(ui::page("Lara Asistan", &body)).into_response()
}

async fn asistan_send(State(st): State<AppState>, mut fields: Multipart) -> Response {
    let mut text = String::new();
    let mut attachment: Option<String> = None;
    while let Ok(Some(field)) = fields.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        let orig = field.file_name().map(|f| f.to_string()).unwrap_or_default();
        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(_) => return (StatusCode::BAD_REQUEST, "Form verisi okunamadi").into_response(),
        };
        match name.as_str() {
            "text" => text = String::from_utf8_lossy(&bytes).trim().to_string(),
            "attachment" if !bytes.is_empty() => {
                let ext = std::path::Path::new(&orig)
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase())
                    .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif"));
                let ext = ext.unwrap_or_else(|| "png".to_string());
                if bytes.len() > 8 * 1024 * 1024 {
                    return Redirect::to("/asistan?prompt=G%C3%B6rsel+8+MB%27dan+k%C3%BC%C3%A7%C3%BCk+olmal%C4%B1.")
                        .into_response();
                }
                let fname = format!("{}.{}", uuid::Uuid::new_v4(), ext);
                if let Err(e) = tokio::fs::write(render::uploads_dir().join(&fname), &bytes).await
                {
                    db_log("asistan ek yazma", &e);
                } else {
                    attachment = Some(fname);
                }
            }
            _ => {}
        }
    }
    if text.is_empty() && attachment.is_none() {
        return Redirect::to("/asistan").into_response();
    }
    if text.is_empty() {
        text = "Görsel paylaştım, incele bakalım.".to_string();
    }
    let _ = sqlx::query("INSERT INTO messages (role, content, attachment) VALUES ('user', ?, ?)")
        .bind(&text)
        .bind(&attachment)
        .execute(&st.pool)
        .await;
    let hist = sqlx::query_as::<_, (String, String)>(
        "SELECT role, content FROM (SELECT id, role, content FROM messages WHERE content <> '' ORDER BY id DESC LIMIT 20) ORDER BY id ASC",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("asistan gecmisi", &e);
        Vec::new()
    });
    let history = hist
        .into_iter()
        .map(|(r, c)| serde_json::json!({"role": r, "content": c}))
        .collect();
    let sys = "Sen Lara'sin: TikTok/Reels video asistani. Araclari kullanarak viral arsivde arama yap, projeleri incele ve senaryo yaz. Turkce, net ve yardimci ol.";
    let answer = match llm::Llm::resolve(&st.pool).await {
        Ok(client) => match client
            .run_agent(&st.pool, sys, history, llm::tool_definitions(), 1600)
            .await
        {
            Ok(ans) => ans,
            Err(e) => format!("Hata: {e}"),
        },
        Err(e) => format!("Hata: {e}"),
    };
    let _ = sqlx::query("INSERT INTO messages (role, content) VALUES ('assistant', ?)")
        .bind(&answer)
        .execute(&st.pool)
        .await;
    Redirect::to("/asistan").into_response()
}

async fn asistan_clear(State(st): State<AppState>) -> Response {
    let _ = sqlx::query("DELETE FROM messages")
        .execute(&st.pool)
        .await;
    Redirect::to("/asistan").into_response()
}

// ---------- Ayarlar & Hesap Baglama ----------
#[derive(Deserialize)]
struct AyarlarQuery {
    msg: Option<String>,
}

#[derive(Deserialize)]
struct AyarlarForm {
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    llm_provider: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    scrapegraph_api_key: String,
    #[serde(default)]
    groq_api_key: String,
    #[serde(default)]
    openai_api_key: String,
    #[serde(default)]
    tiktok_client_key: String,
    #[serde(default)]
    tiktok_client_secret: String,
    #[serde(default)]
    meta_app_id: String,
    #[serde(default)]
    meta_app_secret: String,
    #[serde(default)]
    public_base_url: String,
}

#[derive(Deserialize)]
struct AccountForm {
    platform: String,
    #[serde(default)]
    handle: String,
    #[serde(default)]
    external_id: String,
    access_token: String,
}

#[derive(Deserialize)]
struct OAuthCallbackQuery {
    code: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
    state: Option<String>,
}

fn mask_key(val: &str, env_set: bool) -> String {
    if env_set {
        "Ortam degiskeni kullaniliyor".into()
    } else if val.trim().is_empty() {
        "Anahtar kaydedilmedi".into()
    } else {
        let tail: String = val
            .trim()
            .chars()
            .rev()
            .take(4)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        format!("Kayitli (****{tail})")
    }
}

async fn get_db_setting(pool: &SqlitePool, key: &str) -> String {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

async fn set_db_setting(pool: &SqlitePool, key: &str, val: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(val.trim())
    .execute(pool)
    .await
    .map(|_| ())
}

async fn delete_db_setting(pool: &SqlitePool, key: &str) {
    let _ = sqlx::query("DELETE FROM settings WHERE key = ?")
        .bind(key)
        .execute(pool)
        .await;
}

const OAUTH_STATE_TTL_SECS: i64 = 600;

async fn store_oauth_state(pool: &SqlitePool, key: &str) -> Result<String, String> {
    let state = uuid::Uuid::new_v4().simple().to_string();
    let val = format!("{state}:{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0));
    set_db_setting(pool, key, &val).await.map_err(|e| e.to_string())?;
    Ok(state)
}

async fn check_oauth_state(pool: &SqlitePool, key: &str, given: &Option<String>) -> bool {
    let stored = get_db_setting(pool, key).await;
    delete_db_setting(pool, key).await;
    let Some(g) = given.as_deref() else { return false };
    let mut parts = stored.splitn(2, ':');
    let want = parts.next().unwrap_or("");
    let ts: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    !want.is_empty() && want == g && now - ts < OAUTH_STATE_TTL_SECS
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Sessiz basarisizliklari onlemek icin eksik medya araclarini acilista bildirir.
async fn warn_missing_media_tools() {
    let ffmpeg = tokio::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ffmpeg {
        eprintln!(
            "UYARI: ffmpeg/ffprobe bulunamadi; transkript, kurgu ve render calismaz (apt install ffmpeg)."
        );
    }
    if carousel::find_chrome().is_none() {
        eprintln!("UYARI: Chrome/Chromium bulunamadi; carousel PNG uretimi calismaz.");
    }
}

async fn resolve_base_url(pool: &SqlitePool) -> String {
    let public = db::get_setting(pool, "LARA_PUBLIC_URL", "public_base_url").await;
    let addr = std::env::var("LARA_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".into());
    base_url_from(public.as_deref(), &addr)
}

/// Host/Origin kapisi: DNS rebinding (Host) ve CSRF (Origin/Referer).
/// Loopback ve IP-literal Host'lar serbest; alan adlari yalnizca LARA_ADDR,
/// public_base_url ve LARA_ALLOWED_HOSTS icindeyse kabul edilir.
async fn guard(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    if !host_allowed(&host, &st.pool).await {
        return (StatusCode::MISDIRECTED_REQUEST, "Gecersiz Host").into_response();
    }
    if matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) {
        let origin = req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok());
        let referer = req.headers().get(header::REFERER).and_then(|v| v.to_str().ok());
        if !origin_allowed(origin, referer, &host) {
            return (StatusCode::FORBIDDEN, "Cross-origin istek reddedildi").into_response();
        }
    }
    next.run(req).await
}

/// "127.0.0.1:7878" -> "127.0.0.1", "[::1]:7878" -> "::1", kucuk harf.
fn host_only(value: &str) -> String {
    let v = value.trim().to_ascii_lowercase();
    if let Some(rest) = v.strip_prefix('[')
        && let Some(end) = rest.find(']')
    {
        return rest[..end].to_string();
    }
    v.split(':').next().unwrap_or_default().to_string()
}

fn is_ip_literal(host: &str) -> bool {
    host.parse::<std::net::Ipv4Addr>().is_ok() || host.parse::<std::net::Ipv6Addr>().is_ok()
}

async fn host_allowed(host: &str, pool: &SqlitePool) -> bool {
    let h = host_only(host);
    if h.is_empty() {
        return false;
    }
    if h == "localhost" || is_ip_literal(&h) {
        return true;
    }
    let addr = std::env::var("LARA_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".into());
    let mut extra = vec![host_only(&addr)];
    if let Some(public) = db::get_setting(pool, "LARA_PUBLIC_URL", "public_base_url").await
        && let Some(after_scheme) = public.split("://").nth(1)
    {
        extra.push(host_only(after_scheme.split('/').next().unwrap_or_default()));
    }
    if let Ok(list) = std::env::var("LARA_ALLOWED_HOSTS") {
        extra.extend(list.split(',').map(host_only).filter(|s| !s.is_empty()));
    }
    extra.iter().any(|a| a == &h)
}

/// Origin varsa yalnizca o; yoksa Referer; ikisi de yoksa (curl, MCP, yerel
/// istemciler) izin ver. `Origin: null` her zaman reddedilir.
fn origin_allowed(origin: Option<&str>, referer: Option<&str>, host: &str) -> bool {
    if let Some(o) = origin {
        return !o.eq_ignore_ascii_case("null") && same_host(o, host);
    }
    match referer {
        Some(r) => same_host(r, host),
        None => true,
    }
}

fn same_host(url: &str, host: &str) -> bool {
    let after_scheme = url.split("://").nth(1).unwrap_or_default();
    let got = host_only(after_scheme.split('/').next().unwrap_or_default());
    !got.is_empty() && got == host_only(host)
}

/// OAuth callback adresini kurar. `public_base_url` bossa dinleme adresine duser;
/// `0.0.0.0` istemcinin erisebilecegi bir adres olmadigi icin `127.0.0.1`'e cevrilir.
fn base_url_from(public: Option<&str>, addr: &str) -> String {
    if let Some(p) = public {
        let t = p.trim().trim_end_matches('/');
        if !t.is_empty() {
            return t.to_string();
        }
    }
    format!("http://{}", addr.trim().replace("0.0.0.0", "127.0.0.1"))
}

/// Meta/TikTok yalnizca https callback kabul eder; degilse kullaniciyi ayarlara yonlendir.
fn oauth_base_or_msg(base: &str) -> Result<String, String> {
    if base.starts_with("https://") {
        return Ok(base.to_string());
    }
    Err(format!(
        "OAuth icin Ayarlar'da Genel HTTPS URL girin (su an {base}). Platformlar yalnizca https callback kabul eder."
    ))
}

async fn ayarlar_page(State(st): State<AppState>, Query(q): Query<AyarlarQuery>) -> Response {
    let ant_env = std::env::var("ANTHROPIC_API_KEY")
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false);
    let ant_db = get_db_setting(&st.pool, "anthropic_api_key").await;
    let model = {
        let m = get_db_setting(&st.pool, "anthropic_model").await;
        if m.is_empty() { "claude-sonnet-4-5".into() } else { m }
    };
    let prov_cur = get_db_setting(&st.pool, "llm_provider").await;
    let sel = |v: &str| if prov_cur == v { " selected" } else { "" };
    let (pv_api, pv_claude, pv_codex, pv_gemini) = (sel("api"), sel("claude"), sel("codex"), sel("gemini"));
    let sg_env = std::env::var("SCRAPEGRAPH_API_KEY")
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false);
    let sg_db = get_db_setting(&st.pool, "scrapegraph_api_key").await;
    let groq_env = std::env::var("GROQ_API_KEY")
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false);
    let groq_db = get_db_setting(&st.pool, "groq_api_key").await;
    let oai_env = std::env::var("OPENAI_API_KEY")
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false);
    let oai_db = get_db_setting(&st.pool, "openai_api_key").await;
    let tt_key = get_db_setting(&st.pool, "tiktok_client_key").await;
    let tt_sec = get_db_setting(&st.pool, "tiktok_client_secret").await;
    let ig_id = get_db_setting(&st.pool, "meta_app_id").await;
    let ig_sec = get_db_setting(&st.pool, "meta_app_secret").await;
    let pub_url = get_db_setting(&st.pool, "public_base_url").await;

    let accounts = sqlx::query_as::<_, (i64, String, String, String, String)>(
        "SELECT id, platform, handle, external_id, created_at FROM accounts ORDER BY id DESC",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("hesap listesi", &e);
        Vec::new()
    });

    let acc_html = if accounts.is_empty() {
        r#"<p class="muted">Henuz bagli sosyal hesap yok.</p>"#.into()
    } else {
        accounts
            .iter()
            .map(|(id, plat, handle, ext, date)| {
                let h = if handle.is_empty() { "—" } else { handle.as_str() };
                format!(
                    r#"<div class="card" style="display:flex;justify-content:space-between;align-items:center">
<div><span class="tag">{plat}</span> <strong>{h}</strong> <span class="muted">({ext} · {date})</span></div>
<form class="inline" method="post" action="/ayarlar/account/{id}/delete"><button class="btn btn-ghost danger">Kaldir</button></form>
</div>"#,
                    plat = ui::esc(plat),
                    h = ui::esc(h),
                    ext = ui::esc(ext),
                    date = ui::esc(date),
                    id = id
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let exe_path = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "lara.exe".into());
    let db_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| default_db_url());
    let mcp_db_url = match db_url.strip_prefix("sqlite:") {
        Some(rest) => {
            let p = PathBuf::from(rest);
            if p.is_relative() {
                format!(
                    "sqlite:{}",
                    std::env::current_dir()
                        .unwrap_or_else(|_| PathBuf::from("."))
                        .join(p)
                        .display()
                        .to_string()
                        .replace('\\', "/")
                )
            } else {
                db_url.clone()
            }
        }
        None => db_url.clone(),
    };
    let mcp_json = serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "lara": {
                "command": exe_path,
                "args": ["mcp"],
                "env": { "DATABASE_URL": mcp_db_url }
            }
        }
    }))
    .unwrap_or_default();

    let ant_hint = mask_key(&ant_db, ant_env);
    let sg_hint = mask_key(&sg_db, sg_env);
    let groq_hint = mask_key(&groq_db, groq_env);
    let oai_hint = mask_key(&oai_db, oai_env);
    let tt_hint = mask_key(&tt_sec, false);
    let ig_hint = mask_key(&ig_sec, false);
    let msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();

    let body = format!(
        r#"<h1>Ayarlar &amp; Hesaplar</h1>{msg}
<form method="post" class="card">
<h2>Yapay Zeka Bağlantısı</h2>
<label>Yapay zeka sağlayıcı</label><select name="llm_provider">
<option value="api"{pv_api}>Anthropic API anahtarı</option>
<option value="claude"{pv_claude}>Claude aboneliğim (Claude Code CLI girişi, API gerekmez)</option>
<option value="codex"{pv_codex}>ChatGPT aboneliğim (Codex CLI girişi)</option>
<option value="gemini"{pv_gemini}>Gemini hesabım (Gemini CLI girişi)</option>
</select>
<p class="muted">Abonelik modu için ilgili CLI'ı bilgisayara kur ve terminalde bir kez giriş yap (örn. <code>claude</code> → /login). Lara resmi CLI'ı çalıştırır; token'ına dokunmaz. Bu modda araç çağrısı (asistanın arşivde arama yapması) kapalıdır, düz sohbet/senaryo çalışır.</p>
<h2>Anthropic, ScrapeGraphAI &amp; Whisper</h2>
<p class="muted">Anthropic: {ant_hint} · ScrapeGraphAI: {sg_hint} · Groq: {groq_hint} · OpenAI: {oai_hint}</p>
<label>Anthropic API anahtari</label><input type="password" name="api_key" placeholder="sk-ant-... (degistirmek istemiyorsan bos birak)">
<label>Model</label><input name="model" value="{model}">
<label>ScrapeGraphAI API anahtari</label><input type="password" name="scrapegraph_api_key" placeholder="sgai-... (degistirmek istemiyorsan bos birak)">
<label>Groq API anahtari (Hizli Whisper altyazi icin)</label><input type="password" name="groq_api_key" placeholder="gsk_... (degistirmek istemiyorsan bos birak)">
<label>OpenAI API anahtari (Whisper alternatifi)</label><input type="password" name="openai_api_key" placeholder="sk-... (degistirmek istemiyorsan bos birak)">
<hr style="border:0;border-top:1px solid var(--line);margin:20px 0">
<h2>TikTok &amp; Instagram OAuth Uygulamalari</h2>
<label>TikTok Client Key</label><input name="tiktok_client_key" value="{tt_key}" placeholder="aw...">
<label>TikTok Client Secret ({tt_hint})</label><input type="password" name="tiktok_client_secret" placeholder="degistirmek istemiyorsan bos birak">
<label>Meta App ID (Instagram)</label><input name="meta_app_id" value="{ig_id}" placeholder="1234567890">
<label>Meta App Secret ({ig_hint})</label><input type="password" name="meta_app_secret" placeholder="degistirmek istemiyorsan bos birak">
<label>Genel HTTPS URL (Instagram Reels &amp; OAuth callback icin)</label><input name="public_base_url" value="{pub_url}" placeholder="https://lara.senindomainin.com">
<div class="row"><button class="btn" type="submit">Kaydet</button></div></form>

<div class="card">
<h2>Sosyal Hesap Bagla</h2>
<div class="row" style="margin-top:6px">
<a class="btn" href="/oauth/tiktok/start">TikTok ile Baglan (OAuth)</a>
<a class="btn btn-ghost" href="/oauth/instagram/start">Instagram ile Baglan (OAuth)</a>
</div>
<form method="post" action="/ayarlar/account" style="margin-top:16px">
<h3>Manuel Hesap / Gelistirici Tokeni Ekle</h3>
<label>Platform</label><select name="platform"><option value="tiktok">TikTok</option><option value="instagram">Instagram</option></select>
<label>Kullanici Adi (@handle)</label><input name="handle" placeholder="@hesabim">
<label>Harici Kimlik (Instagram Business User ID / TikTok open_id)</label><input name="external_id" placeholder="17841400...">
<label>Access Token</label><input type="password" name="access_token" required placeholder="Token">
<div class="row"><button class="btn btn-ghost" type="submit">Hesabi Ekle</button></div>
</form>
</div>

<h2>Bagli Hesaplar</h2>{acc_html}
<div class="card"><h2>Lara MCP Baglantisi (Faz 7)</h2>
<p class="muted">Claude Desktop, Claude Code veya Cursor MCP ayarina su blogu ekleyebilirsin:</p>
<pre class="script-body" style="background:var(--bg);padding:12px;border-radius:10px;overflow:auto">{mcp_json}</pre></div>"#,
        msg = msg,
        ant_hint = ui::esc(&ant_hint),
        sg_hint = ui::esc(&sg_hint),
        groq_hint = ui::esc(&groq_hint),
        oai_hint = ui::esc(&oai_hint),
        model = ui::esc(&model),
        tt_key = ui::esc(&tt_key),
        tt_hint = ui::esc(&tt_hint),
        ig_id = ui::esc(&ig_id),
        ig_hint = ui::esc(&ig_hint),
        pub_url = ui::esc(&pub_url),
        acc_html = acc_html,
        mcp_json = ui::esc(&mcp_json)
    );
    Html(ui::page("Ayarlar", &body)).into_response()
}

async fn ayarlar_save(State(st): State<AppState>, Form(input): Form<AyarlarForm>) -> Response {
    let mut failures: Vec<String> = Vec::new();
    let secret_pairs = [
        ("anthropic_api_key", input.api_key.as_str()),
        ("scrapegraph_api_key", input.scrapegraph_api_key.as_str()),
        ("groq_api_key", input.groq_api_key.as_str()),
        ("openai_api_key", input.openai_api_key.as_str()),
        ("tiktok_client_secret", input.tiktok_client_secret.as_str()),
        ("meta_app_secret", input.meta_app_secret.as_str()),
    ];
    for (k, v) in secret_pairs {
        if !v.trim().is_empty()
            && let Err(e) = set_db_setting(&st.pool, k, v).await
        {
            db_log(k, &e);
            failures.push(k.to_string());
        }
    }
    for (k, v) in [
        ("tiktok_client_key", input.tiktok_client_key.as_str()),
        ("meta_app_id", input.meta_app_id.as_str()),
        ("public_base_url", input.public_base_url.as_str()),
    ] {
        if let Err(e) = set_db_setting(&st.pool, k, v).await {
            db_log(k, &e);
            failures.push(k.to_string());
        }
    }

    let prov = match input.llm_provider.as_str() {
        p @ ("claude" | "codex" | "gemini") => p,
        _ => "api",
    };
    if let Err(e) = set_db_setting(&st.pool, "llm_provider", prov).await {
        db_log("llm_provider", &e);
        failures.push("llm_provider".to_string());
    }
    let m = if input.model.trim().is_empty() {
        "claude-sonnet-4-5"
    } else {
        input.model.trim()
    };
    if let Err(e) = set_db_setting(&st.pool, "anthropic_model", m).await {
        db_log("anthropic_model", &e);
        failures.push("anthropic_model".to_string());
    }
    if failures.is_empty() {
        Redirect::to("/ayarlar?msg=Ayarlar%20kaydedildi").into_response()
    } else {
        Redirect::to(&format!(
            "/ayarlar?msg={}",
            urlencode(&format!("Kaydedilemedi: {} — sunucu loglarina bakin", failures.join(", ")))
        ))
        .into_response()
    }
}

async fn ayarlar_add_account(
    State(st): State<AppState>,
    Form(input): Form<AccountForm>,
) -> Response {
    let tok = input.access_token.trim();
    if tok.is_empty() {
        return Redirect::to("/ayarlar?msg=Token%20gerekli").into_response();
    }
    let plat = if input.platform.trim() == "instagram" {
        "instagram"
    } else {
        "tiktok"
    };
    match sqlx::query(
        "INSERT INTO accounts (platform, handle, external_id, access_token) VALUES (?, ?, ?, ?)",
    )
    .bind(plat)
    .bind(input.handle.trim())
    .bind(input.external_id.trim())
    .bind(tok)
    .execute(&st.pool)
    .await
    {
        Ok(_) => Redirect::to("/ayarlar?msg=Hesap%20eklendi").into_response(),
        Err(e) => {
            db_log("hesap ekle", &e);
            Redirect::to(&format!("/ayarlar?msg={}", urlencode(&format!("Hesap eklenemedi: {e}")))).into_response()
        }
    }
}

async fn ayarlar_delete_account(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    if let Err(e) = sqlx::query("DELETE FROM accounts WHERE id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        db_log("hesap sil", &e);
        return Redirect::to(&format!("/ayarlar?msg={}", urlencode(&format!("Hesap silinemedi: {e}")))).into_response();
    }
    Redirect::to("/ayarlar?msg=Hesap%20kaldirildi").into_response()
}

async fn oauth_tiktok_start(State(st): State<AppState>) -> Response {
    let Some(key) = db::get_setting(&st.pool, "TIKTOK_CLIENT_KEY", "tiktok_client_key").await else {
        return Redirect::to("/ayarlar?msg=Once%20TikTok%20Client%20Key%20kaydedin").into_response();
    };
    let state = match store_oauth_state(&st.pool, "oauth_state_tiktok").await {
        Ok(s) => s,
        Err(e) => return Redirect::to(&format!("/ayarlar?msg={}", urlencode(&format!("OAuth state kaydedilemedi: {e}")))).into_response(),
    };
    let base = match oauth_base_or_msg(&resolve_base_url(&st.pool).await) {
        Ok(b) => b,
        Err(msg) => return Redirect::to(&format!("/ayarlar?msg={}", urlencode(&msg))).into_response(),
    };
    let redir = format!("{base}/oauth/tiktok/callback");
    Redirect::to(&publish::tiktok_auth_url(&key, &redir, &state)).into_response()
}

async fn oauth_tiktok_callback(
    State(st): State<AppState>,
    Query(q): Query<OAuthCallbackQuery>,
) -> Response {
    if let Some(err) = q.error.or(q.error_description) {
        let _ = delete_db_setting(&st.pool, "oauth_state_tiktok").await;
        return Redirect::to(&format!("/ayarlar?msg={}", urlencode(&err))).into_response();
    }
    if !check_oauth_state(&st.pool, "oauth_state_tiktok", &q.state).await {
        return Redirect::to("/ayarlar?msg=OAuth%20state%20dogrulanamadi%20(CSRF).%20Baglantiyi%20yeniden%20baslatin").into_response();
    }
    let Some(code) = q.code else {
        return Redirect::to("/ayarlar?msg=TikTok%20OAuth%20kodu%20eksik").into_response();
    };
    let key = db::get_setting(&st.pool, "TIKTOK_CLIENT_KEY", "tiktok_client_key")
        .await
        .unwrap_or_default();
    let sec = db::get_setting(&st.pool, "TIKTOK_CLIENT_SECRET", "tiktok_client_secret")
        .await
        .unwrap_or_default();
    let redir = format!("{}/oauth/tiktok/callback", resolve_base_url(&st.pool).await);
    match publish::tiktok_exchange_code(&key, &sec, &code, &redir).await {
        Ok((open_id, token, refresh, expires_in)) => {
            let exp = (unix_now() + expires_in).to_string();
            let result = sqlx::query(
                "INSERT INTO accounts (platform, handle, external_id, access_token, refresh_token, expires_at) VALUES ('tiktok', ?, ?, ?, ?, ?)",
            )
            .bind(&open_id)
            .bind(&open_id)
            .bind(&token)
            .bind(&refresh)
            .bind(&exp)
            .execute(&st.pool)
            .await;
            match result {
                Ok(_) => Redirect::to("/ayarlar?msg=TikTok%20hesabi%20baglandi").into_response(),
                Err(e) => {
                    db_log("tiktok hesap kaydi", &e);
                    Redirect::to(&format!("/ayarlar?msg={}", urlencode(&format!("Hesap kaydedilemedi: {e}")))).into_response()
                }
            }
        }
        Err(e) => Redirect::to(&format!("/ayarlar?msg={}", urlencode(&e))).into_response(),
    }
}

async fn oauth_instagram_start(State(st): State<AppState>) -> Response {
    let Some(app_id) = db::get_setting(&st.pool, "META_APP_ID", "meta_app_id").await else {
        return Redirect::to("/ayarlar?msg=Once%20Meta%20App%20ID%20kaydedin").into_response();
    };
    let state = match store_oauth_state(&st.pool, "oauth_state_instagram").await {
        Ok(s) => s,
        Err(e) => return Redirect::to(&format!("/ayarlar?msg={}", urlencode(&format!("OAuth state kaydedilemedi: {e}")))).into_response(),
    };
    let base = match oauth_base_or_msg(&resolve_base_url(&st.pool).await) {
        Ok(b) => b,
        Err(msg) => return Redirect::to(&format!("/ayarlar?msg={}", urlencode(&msg))).into_response(),
    };
    let redir = format!("{base}/oauth/instagram/callback");
    Redirect::to(&publish::instagram_auth_url(&app_id, &redir, &state)).into_response()
}

async fn oauth_instagram_callback(
    State(st): State<AppState>,
    Query(q): Query<OAuthCallbackQuery>,
) -> Response {
    if let Some(err) = q.error.or(q.error_description) {
        let _ = delete_db_setting(&st.pool, "oauth_state_instagram").await;
        return Redirect::to(&format!("/ayarlar?msg={}", urlencode(&err))).into_response();
    }
    if !check_oauth_state(&st.pool, "oauth_state_instagram", &q.state).await {
        return Redirect::to("/ayarlar?msg=OAuth%20state%20dogrulanamadi%20(CSRF).%20Baglantiyi%20yeniden%20baslatin").into_response();
    }
    let Some(code) = q.code else {
        return Redirect::to("/ayarlar?msg=Instagram%20OAuth%20kodu%20eksik").into_response();
    };
    let app_id = db::get_setting(&st.pool, "META_APP_ID", "meta_app_id")
        .await
        .unwrap_or_default();
    let sec = db::get_setting(&st.pool, "META_APP_SECRET", "meta_app_secret")
        .await
        .unwrap_or_default();
    let redir = format!("{}/oauth/instagram/callback", resolve_base_url(&st.pool).await);
    match publish::instagram_exchange_code(&app_id, &sec, &code, &redir).await {
        Ok((ig_id, username, token, expires_in)) => {
            let exp = (unix_now() + expires_in).to_string();
            let result = sqlx::query(
                "INSERT INTO accounts (platform, handle, external_id, access_token, expires_at) VALUES ('instagram', ?, ?, ?, ?)",
            )
            .bind(&username)
            .bind(&ig_id)
            .bind(&token)
            .bind(&exp)
            .execute(&st.pool)
            .await;
            match result {
                Ok(_) => {
                    let msg = if expires_in < 86_400 {
                        format!(
                            "Instagram hesabi baglandi ama yalnizca kisa omurlu token alinabildi (~{} dk). 1 saat sonra yeniden baglanmaniz gerekir.",
                            expires_in / 60
                        )
                    } else {
                        "Instagram hesabi baglandi".to_string()
                    };
                    Redirect::to(&format!("/ayarlar?msg={}", urlencode(&msg))).into_response()
                }
                Err(e) => {
                    db_log("instagram hesap kaydi", &e);
                    Redirect::to(&format!("/ayarlar?msg={}", urlencode(&format!("Hesap kaydedilemedi: {e}")))).into_response()
                }
            }
        }
        Err(e) => Redirect::to(&format!("/ayarlar?msg={}", urlencode(&e))).into_response(),
    }
}

// ---------- Kurgu Stüdyosu ----------
#[derive(sqlx::FromRow)]
struct RenderRow {
    id: i64,
    #[allow(dead_code)]
    project_id: Option<i64>,
    script_id: Option<i64>,
    template: String,
    hook: String,
    cta: String,
    captions: String,
    input_path: String,
    output_name: Option<String>,
    status: String,
    remove_silence: i64,
    error: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
struct KurguQuery {
    script_id: Option<i64>,
    template: Option<String>,
    hook: Option<String>,
    comment_author: Option<String>,
    comment_text: Option<String>,
    msg: Option<String>,
}

async fn kurgu_page(State(st): State<AppState>, Query(q): Query<KurguQuery>) -> Response {
    let mut kurgu_db_warn: Option<String> = None;
    let scripts = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, title FROM scripts ORDER BY id DESC LIMIT 100",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("kurgu senaryolari", &e);
        kurgu_db_warn = Some(e.to_string());
        Vec::new()
    });

    let renders = sqlx::query_as::<_, RenderRow>(
        "SELECT id, project_id, script_id, template, hook, cta, captions, input_path, output_name, status, remove_silence, error, created_at FROM renders ORDER BY id DESC LIMIT 50",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("kurgu listesi", &e);
        kurgu_db_warn = Some(e.to_string());
        Vec::new()
    });

    let (mut prefill_hook, prefill_captions, prefill_cta) = if let Some(sid) = q.script_id {
        let body = match sqlx::query_scalar::<_, String>("SELECT body FROM scripts WHERE id = ?")
            .bind(sid)
            .fetch_optional(&st.pool)
            .await
        {
            Ok(v) => v.unwrap_or_default(),
            Err(e) => {
                db_log("kurgu prefill senaryo", &e);
                String::new()
            }
        };
        if body.is_empty() {
            (String::new(), String::new(), String::new())
        } else {
            let (h, b, c) = parse_script_sections(&body);
            let caps = if b.is_empty() { body } else { b };
            (h, caps, c)
        }
    } else {
        (String::new(), String::new(), String::new())
    };
    if let Some(ref hk) = q.hook
        && !hk.trim().is_empty()
    {
        prefill_hook = hk.trim().to_string();
    }

    let script_opts = scripts
        .iter()
        .map(|(id, t)| {
            let sel = if q.script_id == Some(*id) {
                " selected"
            } else {
                ""
            };
            format!(
                r#"<option value="{id}"{sel}>{}</option>"#,
                ui::esc(&truncate(t, 80))
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let list = if renders.is_empty() {
        r#"<p class="muted">Henuz kurgu yok. Video yukleyip ilk kurguyu baslatabilirsin.</p>"#.into()
    } else {
        renders
            .iter()
            .map(|r| {
                let script_tag = r
                    .script_id
                    .map(|sid| format!(r#" <span class="tag">Senaryo #{sid}</span>"#))
                    .unwrap_or_default();
                let sc = match r.status.as_str() {
                    "done" => "done",
                    "failed" => "failed",
                    _ => "queued",
                };
                let warn_mark = r
                    .error
                    .as_ref()
                    .filter(|e| !e.trim().is_empty())
                    .map(|_| r#" <span class="tag" title="Detay icin kurgu sayfasini acin">Uyari</span>"#)
                    .unwrap_or("");
                format!(
                    r#"<a class="project-link" href="/kurgu/{id}"><div class="card"><strong>Kurgu #{id}</strong> &nbsp;<span class="tag {sc}">{status}</span>{warn_mark}{script_tag}<div class="muted" style="margin-top:6px;font-size:.88rem">{tpl} · {date}</div></div></a>"#,
                    id = r.id,
                    sc = sc,
                    status = ui::esc(&r.status),
                    warn_mark = warn_mark,
                    script_tag = script_tag,
                    tpl = ui::esc(template_label(&r.template)),
                    date = ui::esc(&r.created_at)
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let mut msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();
    if let Some(e) = kurgu_db_warn {
        msg = format!(r#"<div class="err-box">Veritabanindan kurgular okunamadi: {}</div>{}"#, ui::esc(&e), msg);
    }

    let prefill_tpl = q.template.as_deref().unwrap_or("hook_cta");
    let prefill_ca = q.comment_author.as_deref().unwrap_or("");
    let prefill_ct = q.comment_text.as_deref().unwrap_or("");
    let tpl_opts = [
        ("hook_cta", "Hook + Altyazi + CTA (9:16)"),
        ("comment_reply", "Yorum Yanit Balonu (9:16)"),
        ("bad_good_great", "Kotu / Iyi / Efsane (3 asama)"),
        ("before_after", "Oncesi / Sonrasi"),
        ("top5_list", "Top 5 Geri Sayim"),
        ("vs_compare", "Kontrast / Karsilastirma"),
        ("captions_only", "Sadece Altyazi (9:16)"),
        ("clean_9x16", "Temiz 9:16 Dikey Kesim"),
    ]
    .iter()
    .map(|(val, lbl)| {
        let sel = if prefill_tpl == *val { " selected" } else { "" };
        format!(r#"<option value="{val}"{sel}>{lbl}</option>"#)
    })
    .collect::<Vec<_>>()
    .join("");

    let kurgu_banner = ui::persona_banner(
        "lara-editor.jpg",
        "9:16 Kurgu Şefi · FFmpeg & Whisper",
        "Sessizlikleri atla, altyazıları yak, dikey videoyu hazırla",
        "Jump-Cut ve otomatik Whisper transkript ile ham çekimlerini saniyeler içinde paylaşılabilir 9:16 kurguya dönüştür.",
        "Kurgu Studyosunda hangi sablon ve jump-cut ayarini kullanmaliyim?",
    );

    let body = format!(
        r#"<h1>Kurgu Stüdyosu</h1>{kurgu_banner}{msg}
<form method="post" action="/kurgu/render" enctype="multipart/form-data" class="card">
<label>Video (MP4)</label><input type="file" name="video" accept="video/mp4,video/*" required>
<label>Senaryo (opsiyonel)</label><select name="script_id"><option value="">— Senaryosuz (elle gir) —</option>{script_opts}</select>
<label>Şablon</label><select name="template">{tpl_opts}</select>
<label>Hook (ilk 3 sn ust yazi)</label><input name="hook" value="{hook}" placeholder="Bos birakirsan secili senaryodan otomatik cekilir">
<label>Altyazi metni</label><textarea name="captions" placeholder="Bos birakirsan secili senaryo govdesinden otomatik cekilir">{captions}</textarea>
<div class="row" style="margin-top:8px">
<label style="display:inline-flex;align-items:center;gap:8px;margin:0"><input type="checkbox" name="remove_silence" value="1" checked style="width:auto"> Konusma bosluklarini otomatik kes (Jump-Cut)</label>
<label style="display:inline-flex;align-items:center;gap:8px;margin:0"><input type="checkbox" name="auto_transcribe" value="1" style="width:auto"> Altyazi bossa sesten otomatik cikar (Whisper)</label>
</div>
<label>CTA (son 2.5 sn)</label><input name="cta" value="{cta}" placeholder="Bos birakirsan secili senaryodan otomatik cekilir">
<div class="grid2">
<div><label>Yorum Balonu Kullanici (opsiyonel)</label><input name="comment_author" value="{ca}" placeholder="@izleyici"></div>
<div><label>Yorum Balonu Metni (opsiyonel)</label><input name="comment_text" value="{ct}" placeholder="Videonun ustune yorum cikartmasi ekle"></div>
</div>
<div class="row"><button class="btn" type="submit">Kurguyu Baslat</button></div>
</form>
<h2>Kurgular</h2>{list}"#,
        msg = msg,
        script_opts = script_opts,
        tpl_opts = tpl_opts,
        hook = ui::esc(&prefill_hook),
        captions = ui::esc(&prefill_captions),
        cta = ui::esc(&prefill_cta),
        ca = ui::esc(prefill_ca),
        ct = ui::esc(prefill_ct),
        list = list
    );
    Html(ui::page("Kurgu Stüdyosu", &body)).into_response()
}

async fn kurgu_render(State(st): State<AppState>, mut fields: Multipart) -> Response {
    let mut video_name: Option<String> = None;
    let mut script_id: Option<i64> = None;
    let mut template = String::from("hook_cta");
    let mut hook = String::new();
    let mut cta = String::new();
    let mut captions = String::new();
    let mut comment_author = String::new();
    let mut comment_text = String::new();
    let mut auto_transcribe = false;
    let mut remove_silence = false;

    while let Ok(Some(field)) = fields.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(_) => return (StatusCode::BAD_REQUEST, "Form verisi okunamadi").into_response(),
        };
        match name.as_str() {
            "video" => {
                if !bytes.is_empty() {
                    let fnm = format!("{}.mp4", uuid::Uuid::new_v4());
                    if tokio::fs::write(render::uploads_dir().join(&fnm), &bytes)
                        .await
                        .is_err()
                    {
                        return (StatusCode::INTERNAL_SERVER_ERROR, "Video kaydedilemedi")
                            .into_response();
                    }
                    video_name = Some(fnm);
                }
            }
            "script_id" => {
                let raw = String::from_utf8_lossy(&bytes);
                script_id = raw.trim().parse::<i64>().ok();
            }
            "template" => {
                let val = String::from_utf8_lossy(&bytes).trim().to_string();
                if !val.is_empty() {
                    template = val;
                }
            }
            "hook" => hook = String::from_utf8_lossy(&bytes).trim().to_string(),
            "cta" => cta = String::from_utf8_lossy(&bytes).trim().to_string(),
            "captions" => captions = String::from_utf8_lossy(&bytes).trim().to_string(),
            "comment_author" => comment_author = String::from_utf8_lossy(&bytes).trim().to_string(),
            "comment_text" => comment_text = String::from_utf8_lossy(&bytes).trim().to_string(),
            "auto_transcribe" => auto_transcribe = String::from_utf8_lossy(&bytes).trim() == "1",
            "remove_silence" => remove_silence = String::from_utf8_lossy(&bytes).trim() == "1",
            _ => {}
        }
    }

    let Some(vname) = video_name else {
        return Redirect::to("/kurgu?msg=Lutfen%20bir%20MP4%20videosu%20secin").into_response();
    };

    match queue_render_job(
        &st.pool,
        &vname,
        script_id,
        &template,
        &hook,
        &cta,
        &captions,
        &comment_author,
        &comment_text,
        auto_transcribe,
        remove_silence,
    )
    .await
    {
        Ok(id) => Redirect::to(&format!("/kurgu/{id}")).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("Kurgu hatasi: {e}")).into_response(),
    }
}

// shortcut: parametre listesi uzun; RenderRequest struct'ina bolmek yerine tek cagri noktalarindan duz parametre geciliyor
#[allow(clippy::too_many_arguments)]
pub async fn queue_render_job(
    pool: &SqlitePool,
    vname: &str,
    script_id: Option<i64>,
    template: &str,
    hook_in: &str,
    cta_in: &str,
    captions_in: &str,
    comment_author_in: &str,
    comment_text_in: &str,
    auto_transcribe: bool,
    remove_silence: bool,
) -> Result<i64, String> {
    if !is_safe_filename(vname) {
        return Err("Gecersiz girdi dosya adi".into());
    }
    let mut hook = hook_in.trim().to_string();
    let mut cta = cta_in.trim().to_string();
    let mut captions = captions_in.trim().to_string();
    let comment_author = comment_author_in.trim().to_string();
    let comment_text = comment_text_in.trim().to_string();
    let tpl = if template.trim().is_empty() {
        "hook_cta".to_string()
    } else {
        template.trim().to_string()
    };

    let mut project_id: Option<i64> = None;
    if let Some(sid) = script_id
        && let Ok(Some((pid, sbody))) =
            sqlx::query_as::<_, (i64, String)>("SELECT project_id, body FROM scripts WHERE id = ?")
                .bind(sid)
                .fetch_optional(pool)
                .await
    {
            project_id = Some(pid);
            let (shook, sgovde, scta) = parse_script_sections(&sbody);
            if hook.is_empty() {
                hook = shook;
            }
            if captions.is_empty() && !auto_transcribe {
                captions = if sgovde.is_empty() { sbody } else { sgovde };
            }
            if cta.is_empty() {
                cta = scta;
            }
    }

    let id = sqlx::query(
        "INSERT INTO renders (project_id, script_id, template, hook, cta, captions, comment_author, comment_text, remove_silence, input_path, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'queued')",
    )
    .bind(project_id)
    .bind(script_id)
    .bind(&tpl)
    .bind(&hook)
    .bind(&cta)
    .bind(&captions)
    .bind(&comment_author)
    .bind(&comment_text)
    .bind(if remove_silence { 1i64 } else { 0i64 })
    .bind(vname)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?
    .last_insert_rowid();

    let output_name = format!("render_{id}.mp4");
    render::spawn(
        pool.clone(),
        render::RenderJob {
            id,
            template: tpl,
            input_path: render::uploads_dir().join(vname),
            output_path: render::renders_dir().join(&output_name),
            output_name,
            hook,
            cta,
            captions,
            comment_author,
            comment_text,
            auto_transcribe,
            remove_silence,
        },
    );
    Ok(id)
}

async fn kurgu_detail(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let r = match sqlx::query_as::<_, RenderRow>(
        "SELECT id, project_id, script_id, template, hook, cta, captions, input_path, output_name, status, remove_silence, error, created_at FROM renders WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            db_log("kurgu detay", &e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Veritabani hatasi").into_response();
        }
    };
    let Some(r) = r else {
        return (StatusCode::NOT_FOUND, "Kurgu yok").into_response();
    };

    let sc = match r.status.as_str() {
        "done" => "done",
        "failed" => "failed",
        _ => "queued",
    };

    let refresh_script = if r.status == "queued" || r.status == "processing" {
        r#"<p class="muted">FFmpeg video uzerinde calisiyor, sayfa otomatik yenilenecek...</p><script>setTimeout(function(){ location.reload(); }, 2500);</script>"#
    } else {
        ""
    };

    let err_html = r
        .error
        .as_ref()
        .filter(|e| !e.trim().is_empty())
        .map(|e| {
            if r.status == "done" {
                format!(r#"<div class="err-box" style="border-color:#eab308"><strong>Uyari:</strong> {}</div>"#, ui::esc(e))
            } else {
                format!(r#"<div class="err-box">{}</div>"#, ui::esc(e))
            }
        })
        .unwrap_or_default();

    let output_html = r
        .output_name
        .as_ref()
        .map(|o| {
            format!(
                r#"<div class="card"><h3>Cikti Videosu</h3>
<video controls playsinline style="width:100%;max-width:340px;border-radius:12px;display:block;margin:12px 0" src="/files/renders/{out}"></video>
<div class="row"><a class="btn" href="/files/renders/{out}" download>MP4 Indir</a><a class="btn btn-ghost" href="/paylasimlar?render_id={rid}">Paylas &rarr;</a></div></div>"#,
                out = ui::esc(o),
                rid = r.id
            )
        })
        .unwrap_or_default();

    let hook_disp = if r.hook.is_empty() {
        "—".into()
    } else {
        ui::esc(&r.hook)
    };
    let cta_disp = if r.cta.is_empty() {
        "—".into()
    } else {
        ui::esc(&r.cta)
    };
    let cap_disp = if r.captions.is_empty() {
        "—".into()
    } else {
        ui::esc(&r.captions).replace('\n', "<br>")
    };

    let body = format!(
        r#"<p><a href="/kurgu" class="muted">&larr; Kurgu Stüdyosu</a></p>
<h1>Kurgu #{id}</h1>
<p class="muted">{date}</p>
{refresh_script}
{err_html}
<div class="card">
<p><strong>Durum:</strong> <span class="tag {sc}">{status}</span> &nbsp; <strong>Şablon:</strong> {tpl} &nbsp; <strong>Jump-Cut:</strong> {jc}</p>
<p><strong>Girdi:</strong> <a class="video-link" href="/files/uploads/{ip}" target="_blank">{ip}</a></p>
<p><strong>Hook:</strong> {hook}</p>
<p><strong>CTA:</strong> {cta}</p>
<p><strong>Altyazi:</strong><br>{cap}</p>
</div>
{output_html}
<form method="post" action="/kurgu/{id}/delete" onsubmit="return confirm('Kurguyu ve dosyalarini silmek istedigine emin misin?')"><button class="btn btn-ghost danger">Sil</button></form>"#,
        id = r.id,
        date = ui::esc(&r.created_at),
        refresh_script = refresh_script,
        err_html = err_html,
        sc = sc,
        status = ui::esc(&r.status),
        tpl = ui::esc(template_label(&r.template)),
        jc = if r.remove_silence == 1 { "Evet" } else { "Hayir" },
        ip = ui::esc(&r.input_path),
        hook = hook_disp,
        cta = cta_disp,
        cap = cap_disp,
        output_html = output_html
    );
    Html(ui::page(&format!("Kurgu #{}", r.id), &body)).into_response()
}

async fn kurgu_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let r = sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT input_path, output_name FROM renders WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await
    .ok()
    .flatten();
    if let Some((inp, out)) = r {
        let _ = tokio::fs::remove_file(render::uploads_dir().join(&inp)).await;
        if let Some(o) = out {
            let _ = tokio::fs::remove_file(render::renders_dir().join(&o)).await;
        }
    }
    if let Err(e) = sqlx::query("DELETE FROM renders WHERE id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        db_log("kurgu sil", &e);
    }
    Redirect::to("/kurgu").into_response()
}

// ---------- Dosya Sunumu ----------
pub(crate) fn is_safe_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains(':')
}

/// RFC 7233 Range: bytes=baslangic-bitis (tek aralik). Suffix (-son) ve acik (baslangic-) araliklarini destekler.
/// Gecersiz/karsilanamayan aralikta None doner; cagiran tarafi 416 doner.
pub(crate) fn parse_range_header(value: &str, size: u64) -> Option<(u64, u64)> {
    if size == 0 {
        return None;
    }
    let spec = value.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (s, e) = first.split_once('-')?;
    let (start, end) = if s.trim().is_empty() {
        let n: u64 = e.trim().parse().ok()?;
        if n == 0 {
            return None;
        }
        (size.saturating_sub(n), size - 1)
    } else {
        let start: u64 = s.trim().parse().ok()?;
        let end = if e.trim().is_empty() {
            size - 1
        } else {
            e.trim().parse::<u64>().ok()?.min(size - 1)
        };
        (start, end)
    };
    if start > end || start >= size {
        return None;
    }
    Some((start, end))
}

async fn stream_file(path: PathBuf, start: u64, len: u64) -> Body {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let mut file = match tokio::fs::File::open(&path).await {
        Ok(f) => f,
        Err(_) => return Body::empty(),
    };
    if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
        return Body::empty();
    }
    let stream = futures_util::stream::unfold((file, len), |(mut f, remaining)| async move {
        if remaining == 0 {
            return None;
        }
        let chunk = remaining.min(64 * 1024) as usize;
        let mut buf = vec![0u8; chunk];
        match f.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<Vec<u8>, std::io::Error>(buf), (f, remaining - n as u64)))
            }
            Err(e) => Some((Err(e), (f, 0))),
        }
    });
    Body::from_stream(stream)
}

async fn serve_file_from(dir: PathBuf, name: &str, range: Option<String>) -> Response {
    if !is_safe_filename(name) {
        return (StatusCode::BAD_REQUEST, "Gecersiz dosya adi").into_response();
    }
    let path = dir.join(name);
    let meta = match tokio::fs::metadata(&path).await {
        Ok(m) if m.is_file() => m,
        _ => return (StatusCode::NOT_FOUND, "Dosya yok").into_response(),
    };
    let size = meta.len();
    let ct = if name.ends_with(".mp4") {
        "video/mp4"
    } else if name.ends_with(".webm") {
        "video/webm"
    } else if name.ends_with(".gif") {
        "image/gif"
    } else {
        asset_content_type(name)
    };

    if let Some(range_header) = range {
        match parse_range_header(&range_header, size) {
            Some((start, end)) => {
                let len = end - start + 1;
                let body = stream_file(path, start, len).await;
                return (
                    StatusCode::PARTIAL_CONTENT,
                    [
                        (header::CONTENT_TYPE, ct.to_string()),
                        (header::CONTENT_LENGTH, len.to_string()),
                        (header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}")),
                        (header::ACCEPT_RANGES, "bytes".to_string()),
                    ],
                    body,
                )
                    .into_response();
            }
            None => {
                return (
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    [(header::CONTENT_RANGE, format!("bytes */{size}"))],
                    "Gecersiz aralik",
                )
                    .into_response();
            }
        }
    }

    let body = stream_file(path, 0, size).await;
    (
        [
            (header::CONTENT_TYPE, ct.to_string()),
            (header::CONTENT_LENGTH, size.to_string()),
            (header::ACCEPT_RANGES, "bytes".to_string()),
        ],
        body,
    )
        .into_response()
}

async fn serve_upload(Path(name): Path<String>, headers: axum::http::HeaderMap) -> Response {
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    serve_file_from(render::uploads_dir(), &name, range).await
}

async fn serve_render_file(Path(name): Path<String>, headers: axum::http::HeaderMap) -> Response {
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    serve_file_from(render::renders_dir(), &name, range).await
}

async fn serve_any_file(Path(name): Path<String>, headers: axum::http::HeaderMap) -> Response {
    if !is_safe_filename(&name) {
        return (StatusCode::BAD_REQUEST, "Gecersiz dosya adi").into_response();
    }
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let render_path = render::renders_dir().join(&name);
    if tokio::fs::metadata(&render_path).await.is_ok() {
        return serve_file_from(render::renders_dir(), &name, range).await;
    }
    serve_file_from(render::uploads_dir(), &name, range).await
}

fn assets_dir() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.exists() {
        return local;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(p) = exe.parent()
    {
        let candidate = p.join("assets");
        if candidate.exists() {
            return candidate;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
}

// Binary'ye gomulu gorseller (~2 MB): disk goruntusu yoksa bunlar servis edilir.
static EMBEDDED_ASSETS: &[(&str, &[u8], &str)] = &[
    ("lara-scout.jpg", include_bytes!("../assets/lara-scout.jpg"), "image/jpeg"),
    ("lara-editor.jpg", include_bytes!("../assets/lara-editor.jpg"), "image/jpeg"),
    ("lara-main.jpg", include_bytes!("../assets/lara-main.jpg"), "image/jpeg"),
    ("lara-director.jpg", include_bytes!("../assets/lara-director.jpg"), "image/jpeg"),
    ("michroma.woff2", include_bytes!("../assets/michroma.woff2"), "font/woff2"),
];

fn asset_content_type(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else {
        "application/octet-stream"
    }
}

fn asset_response(bytes: Vec<u8>, ct: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, ct),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        Body::from(bytes),
    )
        .into_response()
}

async fn serve_asset(Path(name): Path<String>) -> Response {
    if !is_safe_filename(&name) {
        return (StatusCode::BAD_REQUEST, "Gecersiz dosya adi").into_response();
    }
    // 1) Diskteki gorunur kopya (gelistirme / override) 2) exe yanindaki assets 3) gomulu
    let disk = assets_dir().join(&name);
    if let Ok(bytes) = tokio::fs::read(&disk).await {
        return asset_response(bytes, asset_content_type(&name));
    }
    if let Some((_, bytes, ct)) = EMBEDDED_ASSETS.iter().find(|(n, _, _)| *n == name) {
        return asset_response(bytes.to_vec(), ct);
    }
    (StatusCode::NOT_FOUND, "Dosya yok").into_response()
}

// ---------- Paylasimlar (Faz 6) ----------
#[derive(sqlx::FromRow)]
struct PostRow {
    id: i64,
    render_id: Option<i64>,
    platform: String,
    caption: String,
    external_post_id: String,
    mode: String,
    status: String,
    views: Option<i64>,
    likes: Option<i64>,
    error: Option<String>,
    posted_at: String,
}

#[derive(Deserialize)]
struct PaylasimQuery {
    render_id: Option<i64>,
    msg: Option<String>,
}

#[derive(Deserialize)]
struct PublishForm {
    render_id: i64,
    account_id: i64,
    #[serde(default)]
    caption: String,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    privacy_level: String,
}

async fn paylasimlar_page(State(st): State<AppState>, Query(q): Query<PaylasimQuery>) -> Response {
    let renders = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, template, created_at FROM renders WHERE status = 'done' ORDER BY id DESC LIMIT 50",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("paylasim render listesi", &e);
        Vec::new()
    });

    let accounts = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, platform, handle FROM accounts ORDER BY id DESC",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("paylasim hesap listesi", &e);
        Vec::new()
    });

    let mut posts_db_error: Option<String> = None;
    let posts = match sqlx::query_as::<_, PostRow>(
        "SELECT id, render_id, platform, caption, external_post_id, mode, status, views, likes, error, posted_at FROM posts ORDER BY id DESC LIMIT 50",
    )
    .fetch_all(&st.pool)
    .await
    {
        Ok(v) => v,
        Err(e) => {
            db_log("paylasimlar listesi", &e);
            posts_db_error = Some(format!("Paylasimlar okunamadi: {e}"));
            Vec::new()
        }
    };

    let render_opts = renders
        .iter()
        .map(|(id, tpl, dt)| {
            let sel = if q.render_id == Some(*id) { " selected" } else { "" };
            format!(
                r#"<option value="{id}"{sel}>Kurgu #{id} ({tpl} · {dt})</option>"#,
                tpl = ui::esc(template_label(tpl)),
                dt = ui::esc(dt)
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let acc_opts = accounts
        .iter()
        .map(|(id, plat, h)| {
            let disp = if h.is_empty() { format!("{plat} #{id}") } else { format!("{plat} · {h}") };
            format!(r#"<option value="{id}">{}</option>"#, ui::esc(&disp))
        })
        .collect::<Vec<_>>()
        .join("");

    let mut msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();
    if let Some(e) = posts_db_error {
        msg = format!(r#"<div class="err-box">{}</div>{}"#, ui::esc(&e), msg);
    }

    let any_pending = posts
        .iter()
        .any(|p| matches!(p.status.as_str(), "queued" | "processing"));
    let auto_refresh = if any_pending {
        r#"<p class="muted">Gonderiler henuz isleniyor — sayfa 4 saniyede bir yenilenir.</p><script>setTimeout(function(){location.reload()},4000)</script>"#
    } else {
        ""
    };

    let form_html = if renders.is_empty() {
        r#"<div class="msg">Yayinlamak icin once <a href="/kurgu">Kurgu Stüdyosu</a>'nda tamamlanmis bir video uretin.</div>"#.into()
    } else if accounts.is_empty() {
        r#"<div class="msg">Once <a href="/ayarlar">Ayarlar</a> sayfasindan bir TikTok veya Instagram hesabi baglayin.</div>"#.into()
    } else {
        format!(
            r#"<form method="post" action="/paylasimlar/publish" class="card">
<label>Tamamlanmis Kurgu</label><select name="render_id">{render_opts}</select>
<label>Hedef Hesap</label><select name="account_id">{acc_opts}</select>
<label>Mod (TikTok)</label><select name="mode"><option value="draft">Taslak / Inbox (Audit oncesi guvenli)</option><option value="direct">Dogrudan Paylas</option></select>
<label>Gizlilik (TikTok - Dogrudan Paylas)</label><select name="privacy_level"><option value="SELF_ONLY" selected>Sadece ben</option><option value="FOLLOWER_OF_CREATOR">Takipcilerim</option><option value="MUTUAL_FOLLOW_FRIENDS">Karsilikli takiplesdigim arkadaslar</option><option value="PUBLIC_TO_EVERYONE">Herkese acik</option></select>
<p class="muted" style="font-size:.8rem;margin-top:-6px">TikTok uygulamaniz denetlenmediyse yalnizca "Sadece ben" secilebilir; TikTok daha genis erisimi reddederse hata mesajinda gorunur.</p>
<label>Aciklama &amp; Hashtag'ler</label><textarea name="caption" placeholder="Aciklama #kesfet #reels"></textarea>
<div class="row"><button class="btn" type="submit">Paylasimi Baslat</button></div>
</form>"#
        )
    };

    let list_html = if posts.is_empty() {
        r#"<p class="muted">Henuz paylasim yok.</p>"#.into()
    } else {
        posts
            .iter()
            .map(|p| {
                let (sc, status_label) = match p.status.as_str() {
                    "published" => ("done", "Yayinlandi"),
                    "failed" => ("failed", "Hata"),
                    "processing" => ("queued", "Isleniyor"),
                    "queued" => ("queued", "Sirada"),
                    "draft" => ("queued", "Taslak (TikTok gelen kutusu)"),
                    other => ("queued", other),
                };
                let mode_label = if p.mode == "draft" { "Taslak/Inbox" } else { "Dogrudan" };
                let err = p
                    .error
                    .as_ref()
                    .filter(|e| !e.trim().is_empty())
                    .map(|e| format!(r#"<div class="err-box" style="margin-top:8px">{}</div>"#, ui::esc(e)))
                    .unwrap_or_default();
                let sync_btn = if p.platform == "tiktok" && !p.external_post_id.is_empty() {
                    format!(r#"<form class="inline" method="post" action="/paylasimlar/{}/sync"><button class="btn btn-ghost">Durum</button></form>"#, p.id)
                } else if p.platform == "instagram" && p.status == "published" {
                    format!(r#"<form class="inline" method="post" action="/paylasimlar/{}/sync"><button class="btn btn-ghost">Metrik Yenile</button></form>"#, p.id)
                } else {
                    String::new()
                };
                format!(
                    r#"<div class="card">
<div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
<div><strong>Paylasim #{id}</strong> <span class="tag">{plat}</span> <span class="tag {sc}">{status}</span> <span class="muted">{mode} · {date}</span></div>
<div class="row" style="margin-top:0">{sync_btn}<form class="inline" method="post" action="/paylasimlar/{id}/delete"><button class="btn btn-ghost danger">Sil</button></form></div>
</div>
<p style="margin:8px 0 4px">{cap}</p>
<p class="muted" style="margin:0;font-size:.86rem">Kurgu: #{rid} · Dis ID: {ext} · Izlenme: {views} · Begeni: {likes}</p>{err}
</div>"#,
                    id = p.id,
                    plat = ui::esc(&p.platform),
                    sc = sc,
                    status = status_label,
                    mode = mode_label,
                    date = ui::esc(&p.posted_at),
                    sync_btn = sync_btn,
                    cap = if p.caption.is_empty() { "—".into() } else { ui::esc(&p.caption) },
                    rid = p.render_id.map(|x| x.to_string()).unwrap_or_else(|| "—".into()),
                    ext = if p.external_post_id.is_empty() { "—".into() } else { ui::esc(&p.external_post_id) },
                    views = p.views.map(|x| x.to_string()).unwrap_or_else(|| "—".into()),
                    likes = p.likes.map(|x| x.to_string()).unwrap_or_else(|| "—".into()),
                    err = err
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let paylasim_banner = ui::persona_banner(
        "lara-director.jpg",
        "Yayın Yöneticisi · TikTok & Reels",
        "Tek tıkla taslak kutusuna gönder veya doğrudan yayınla",
        "Tamamlanan 9:16 kurguları bağlı hesaplarına gönder ve etkileşim metriklerini canlı takip et.",
        "Paylasimlarimdaki metrikleri incele ve bir sonraki paylasim icin aciklama/hashtag oner.",
    );

    let body = format!(
        r#"<h1>Paylaşımlarım</h1>{paylasim_banner}{msg}{auto_refresh}{form_html}<h2>Gonderiler</h2>{list_html}"#
    );
    Html(ui::page("Paylaşımlarım", &body)).into_response()
}

pub async fn queue_publish_job(
    pool: &SqlitePool,
    render_id: i64,
    account_id: i64,
    caption: &str,
    mode_in: &str,
) -> Result<i64, String> {
    queue_publish_job_with_privacy(pool, render_id, account_id, caption, mode_in, "SELF_ONLY").await
}

pub async fn queue_publish_job_with_privacy(
    pool: &SqlitePool,
    render_id: i64,
    account_id: i64,
    caption: &str,
    mode_in: &str,
    privacy_in: &str,
) -> Result<i64, String> {
    let platform = sqlx::query_scalar::<_, String>("SELECT platform FROM accounts WHERE id = ?")
        .bind(account_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Hesap bulunamadi".to_string())?;

    let mode = if mode_in.trim() == "direct" {
        "direct"
    } else {
        "draft"
    };

    let post_id = sqlx::query(
        "INSERT INTO posts (render_id, account_id, platform, caption, mode, status) VALUES (?, ?, ?, ?, ?, 'queued')",
    )
    .bind(render_id)
    .bind(account_id)
    .bind(&platform)
    .bind(caption.trim())
    .bind(mode)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?
    .last_insert_rowid();

    let privacy = publish::normalize_privacy_level(privacy_in).to_string();
    publish::spawn(
        pool.clone(),
        publish::PublishJob {
            post_id,
            account_id,
            render_id,
            caption: caption.trim().to_string(),
            mode: mode.to_string(),
            privacy_level: privacy,
        },
    );
    Ok(post_id)
}

async fn paylasimlar_publish(
    State(st): State<AppState>,
    Form(input): Form<PublishForm>,
) -> Response {
    match queue_publish_job_with_privacy(
        &st.pool,
        input.render_id,
        input.account_id,
        &input.caption,
        &input.mode,
        &input.privacy_level,
    )
    .await
    {
        Ok(id) => Redirect::to(&format!("/paylasimlar?msg=Paylasim%20%23{id}%20kuyruga%20alindi"))
            .into_response(),
        Err(e) => Redirect::to(&format!("/paylasimlar?msg={}", urlencode(&e))).into_response(),
    }
}

async fn paylasimlar_sync(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let platform = sqlx::query_scalar::<_, String>("SELECT platform FROM posts WHERE id = ?")
        .bind(id)
        .fetch_optional(&st.pool)
        .await
        .unwrap_or_else(|e| {
            db_log("paylasim platform", &e);
            None
        })
        .unwrap_or_default();
    let result = if platform == "tiktok" {
        publish::refresh_tiktok_status(&st.pool, id).await
    } else {
        publish::sync_post_metrics(&st.pool, id).await
    };
    match result {
        Ok(msg) => Redirect::to(&format!("/paylasimlar?msg={}", urlencode(&msg))).into_response(),
        Err(e) => Redirect::to(&format!("/paylasimlar?msg={}", urlencode(&e))).into_response(),
    }
}

async fn paylasimlar_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    if let Err(e) = sqlx::query("DELETE FROM posts WHERE id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        db_log("paylasim sil", &e);
    }
    Redirect::to("/paylasimlar").into_response()
}

// ---------- Strateji (Faz 7) ----------
#[derive(Deserialize)]
struct StratejiForm {
    project_id: i64,
    #[serde(default)]
    goal: String,
}

async fn strateji_page(State(st): State<AppState>, Query(q): Query<AyarlarQuery>) -> Response {
    let mut strateji_db_warn: Option<String> = None;
    let projects = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, name FROM projects ORDER BY name",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("strateji projeleri", &e);
        strateji_db_warn = Some(e.to_string());
        Vec::new()
    });

    let strategies = sqlx::query_as::<_, (i64, String, String, String)>(
        "SELECT s.id, p.name, s.body, s.created_at FROM strategies s JOIN projects p ON p.id = s.project_id ORDER BY s.id DESC LIMIT 20",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("strateji listesi", &e);
        if strateji_db_warn.is_none() {
            strateji_db_warn = Some(e.to_string());
        }
        Vec::new()
    });

    let proj_opts = projects
        .iter()
        .map(|(id, n)| format!(r#"<option value="{id}">{}</option>"#, ui::esc(n)))
        .collect::<Vec<_>>()
        .join("");

    let mut msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();
    if let Some(e) = strateji_db_warn {
        msg = format!(r#"<div class="err-box">Veritabanindan stratejiler okunamadi: {}</div>{}"#, ui::esc(&e), msg);
    }

    let form_html = if projects.is_empty() {
        r#"<div class="msg">Önce <a href="/projects/new">proje ekleyin</a>.</div>"#.into()
    } else {
        format!(
            r#"<form method="post" action="/strateji/generate" class="card">
<label>Proje</label><select name="project_id">{proj_opts}</select>
<label>Haftalik Hedef / Odak (opsiyonel)</label><input name="goal" placeholder="Orn. urun tanitimi, haftada 7 kisa video, guven insasi">
<div class="row"><button class="btn" type="submit">7 Gunluk Strateji Uret</button></div>
</form>"#
        )
    };

    let list_html = if strategies.is_empty() {
        r#"<p class="muted">Henuz strateji plani yok.</p>"#.into()
    } else {
        strategies
            .iter()
            .map(|(id, pname, body, date)| {
                format!(
                    r#"<div class="card">
<div style="display:flex;justify-content:space-between;align-items:center">
<div><strong>{pname}</strong> <span class="muted">· {date}</span></div>
<form class="inline" method="post" action="/strateji/{id}/delete"><button class="btn btn-ghost danger">Sil</button></form>
</div>
<pre class="script-body" style="margin-top:12px">{body}</pre>
</div>"#,
                    pname = ui::esc(pname),
                    date = ui::esc(date),
                    id = id,
                    body = ui::esc(body)
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let strateji_banner = ui::persona_banner(
        "lara-main.jpg",
        "Büyüme Stratejisti · 7 Günlük Plan",
        "Pazartesi'den Pazar'a veri destekli içerik takvimi",
        "Viral arşivindeki en yüksek performanslı kancaları proje hafızanla birleştirip 7 günlük net plan üret.",
        "Projelerim icin gelecek 7 gunluk en yuksek donusumlu icerik stratejisini cikar.",
    );

    let body = format!(r#"<h1>İçerik Stratejisi</h1>{strateji_banner}{msg}{form_html}<h2>Planlar</h2>{list_html}"#);
    Html(ui::page("Strateji", &body)).into_response()
}

async fn strateji_generate(State(st): State<AppState>, Form(input): Form<StratejiForm>) -> Response {
    let proj = match sqlx::query_as::<_, (String, String, String, String, String)>(
        "SELECT name, product_desc, niche, brand_style, memory_notes FROM projects WHERE id = ?",
    )
    .bind(input.project_id)
    .fetch_optional(&st.pool)
    .await
    {
        Ok(p) => p,
        Err(e) => {
            db_log("strateji proje", &e);
            return Redirect::to(&format!("/strateji?msg={}", urlencode(&format!("Veritabani hatasi: {e}")))).into_response();
        }
    };

    let Some((name, desc, niche, style, mem)) = proj else {
        return Redirect::to("/strateji?msg=Proje%20bulunamadi").into_response();
    };

    let hooks = sqlx::query_as::<_, (String, String, Option<i64>)>(
        "SELECT hook, format, views FROM videos WHERE hook != '' ORDER BY views DESC, id DESC LIMIT 15",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("strateji hooklari", &e);
        Vec::new()
    });

    let post_stats = sqlx::query_as::<_, (i64, i64)>(
        "SELECT COUNT(*), COALESCE(SUM(likes), 0) FROM posts WHERE status = 'published'",
    )
    .fetch_optional(&st.pool)
    .await
    .unwrap_or_else(|e| {
        db_log("strateji post istatistik", &e);
        None
    })
    .unwrap_or((0, 0));

    let hooks_ctx = if hooks.is_empty() {
        "Arsivde henuz hook ornegi yok.".into()
    } else {
        hooks
            .iter()
            .map(|(h, f, v)| format!("- [{} | {:?} izlenme] {}", f, v, h))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let system = "Sen TikTok/Instagram Reels buyume stratejistisin. Pazartesi'den Pazar'a 7 gunluk net, uygulanabilir haftalik icerik plani olustur. Her gun icin Format, Hook, Konu ve CTA yaz. Turkce, sade ve somut ol.";
    let user = format!(
        "Proje: {name}\nNis: {niche}\nUrun: {desc}\nMarka Stili: {style}\nMarka Hafizasi: {mem}\nHedef: {}\nYayinlanmis Gonderi: {} (Toplam Begeni: {})\n\nViral Arsivden Ornek Hook/Formatlar:\n{hooks_ctx}",
        if input.goal.trim().is_empty() { "genel buyume ve satis" } else { input.goal.trim() },
        post_stats.0,
        post_stats.1
    );

    let llm = match llm::Llm::resolve(&st.pool).await {
        Ok(l) => l,
        Err(e) => return Redirect::to(&format!("/strateji?msg={}", urlencode(&e))).into_response(),
    };
    let plan_text = match llm.complete(system, &user, 1800).await {
        Ok(t) => t,
        Err(e) => return Redirect::to(&format!("/strateji?msg={}", urlencode(&e))).into_response(),
    };

    if let Err(e) = sqlx::query("INSERT INTO strategies (project_id, body) VALUES (?, ?)")
        .bind(input.project_id)
        .bind(&plan_text)
        .execute(&st.pool)
        .await
    {
        db_log("strateji kaydet", &e);
        return Redirect::to(&format!("/strateji?msg={}", urlencode(&format!("Strateji kaydedilemedi: {e}")))).into_response();
    }

    Redirect::to("/strateji?msg=Strateji%20olusturuldu").into_response()
}

async fn strateji_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    if let Err(e) = sqlx::query("DELETE FROM strategies WHERE id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        db_log("strateji sil", &e);
    }
    Redirect::to("/strateji").into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_range_header() {
        assert_eq!(parse_range_header("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range_header("bytes=100-", 1000), Some((100, 999)));
        assert_eq!(parse_range_header("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range_header("bytes=0-9999", 1000), Some((0, 999)));
        assert_eq!(parse_range_header("bytes=1000-2000", 1000), None);
        assert_eq!(parse_range_header("bytes=200-100", 1000), None);
        assert_eq!(parse_range_header("items=0-1", 1000), None);
        assert_eq!(parse_range_header("bytes=-0", 1000), None);
    }

    #[test]
    fn test_hero_scroll_markers() {
        assert!(HERO_HTML.contains("data-scroll-scene"));
        assert!(HERO_HTML.contains("data-scroll-title"));
        assert!(HERO_HTML.contains("data-scroll-card"));
        assert!(HERO_HTML.contains("lara-director.jpg"));
    }

    #[test]
    fn test_parse_script_sections() {
        let sample = "BASLIK: Sabah Kahvesi\nHOOK: Bu hatayi hala yapiyor musun?\nGOVDE: Filtre kahvede su sicakligi cok onemli.\nIkinci adim taze ogutum.\nCTA: Kaydet ve dene!";
        let (hook, body, cta) = parse_script_sections(sample);
        assert_eq!(hook, "Bu hatayi hala yapiyor musun?");
        assert_eq!(
            body,
            "Filtre kahvede su sicakligi cok onemli.\nIkinci adim taze ogutum."
        );
        assert_eq!(cta, "Kaydet ve dene!");
    }

    #[test]
    fn test_is_safe_filename() {
        assert!(is_safe_filename("render_1.mp4"));
        assert!(!is_safe_filename(""));
        assert!(!is_safe_filename("../secret.db"));
        assert!(!is_safe_filename("a/b.mp4"));
        assert!(!is_safe_filename(r"a\b.mp4"));
        assert!(!is_safe_filename("C:test.mp4"));
    }

    #[test]
    fn test_embed_cosine_similarity() {
        let q = embed::embed("filtre kahve tarifi");
        let close = embed::embed("sabah kahve demleme tarifi");
        let far = embed::embed("otomobil lastik basinci");
        assert!(embed::cosine(&q, &close) > embed::cosine(&q, &far));
    }

    #[test]
    fn test_build_multipart_audio() {
        let payload = transcribe::build_multipart_audio_with_format(
            "BOUND",
            "clip.mp3",
            b"ID3DATA",
            "whisper-1",
            "tr",
            "verbose_json",
        );
        let txt = String::from_utf8_lossy(&payload);
        assert!(txt.contains("--BOUND\r\n"));
        assert!(txt.contains("name=\"model\"\r\n\r\nwhisper-1"));
        assert!(txt.contains("name=\"response_format\"\r\n\r\nverbose_json"));
        assert!(txt.contains("filename=\"clip.mp3\""));
        assert!(txt.contains("ID3DATA"));
        assert!(txt.ends_with("--BOUND--\r\n"));
    }

    #[tokio::test]
    async fn test_find_video_variations() {
        let pool = db::connect("sqlite::memory:").await;
        for (url, title, hook) in [
            ("https://t.co/1", "Sabah filtre kahve demleme", "Kahve hatasi"),
            ("https://t.co/2", "Evde V60 kahve tarifi", "Lezzetli kahve sirri"),
            ("https://t.co/3", "Araba lastik basinci olcumu", "Kis lastigi"),
        ] {
            sqlx::query("INSERT INTO videos (platform, url, title, hook) VALUES ('tiktok', ?, ?, ?)")
                .bind(url)
                .bind(title)
                .bind(hook)
                .execute(&pool)
                .await
                .unwrap();
        }
        let vars = find_video_variations(&pool, Some(1), "", 5).await;
        assert_eq!(vars.len(), 2);
        assert_eq!(vars[0]["id"], 2);
    }

    #[test]
    fn test_parse_speech_intervals() {
        let log = "[silencedetect @ 001] silence_start: 1.20\n[silencedetect @ 001] silence_end: 2.70 | silence_duration: 1.50\n";
        let speech = render::parse_speech_intervals(log, 4.0, 0.08);
        assert_eq!(speech.len(), 2);
        assert!((speech[0].0 - 0.0).abs() < 0.01);
        assert!((speech[0].1 - 1.28).abs() < 0.02);
        assert!((speech[1].0 - 2.62).abs() < 0.02);
        assert!((speech[1].1 - 4.0).abs() < 0.01);
    }

    #[test]
    fn test_compute_outlier_multiplier() {
        assert_eq!(
            compute_outlier_multiplier(Some(150_000), Some(10_000), None),
            Some(15.0)
        );
        assert_eq!(
            compute_outlier_multiplier(Some(50_000), None, Some(10_000.0)),
            Some(5.0)
        );
        assert_eq!(compute_outlier_multiplier(None, Some(10_000), None), None);
    }

    #[tokio::test]
    async fn test_mcp_handle_request() {
        let pool = db::connect("sqlite::memory:").await;

        let init = mcp::handle_request(
            &pool,
            &serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        )
        .await
        .expect("initialize yanit donmeli");
        assert_eq!(init["result"]["protocolVersion"], "2024-11-05");

        let notif = mcp::handle_request(
            &pool,
            &serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        )
        .await;
        assert!(notif.is_none());

        let list = mcp::handle_request(
            &pool,
            &serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        )
        .await
        .expect("tools/list yanit donmeli");
        let tools = list["result"]["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 13);
        assert!(tools.iter().all(|t| t.get("inputSchema").is_some()));

        let help = mcp::handle_request(
            &pool,
            &serde_json::json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "get_help", "arguments": {} }
            }),
        )
        .await
        .expect("get_help yanit donmeli");
        let help_txt = help["result"]["content"][0]["text"].as_str().unwrap();
        assert!(help_txt.contains("score_script"));
        assert!(help_txt.contains("clip_long_video"));
    }

    #[test]
    fn base_url_public_ayarini_kirpar_ve_onceler() {
        assert_eq!(base_url_from(Some("https://lara.ornek.com/"), "0.0.0.0:12000"), "https://lara.ornek.com");
        assert_eq!(base_url_from(Some("  https://a.dev//  "), "127.0.0.1:7878"), "https://a.dev");
    }

    #[test]
    fn base_url_bos_public_ayarinda_dinleme_adresine_duser() {
        assert_eq!(base_url_from(None, "0.0.0.0:12000"), "http://127.0.0.1:12000");
        assert_eq!(base_url_from(Some("   "), "0.0.0.0:12000"), "http://127.0.0.1:12000");
        assert_eq!(base_url_from(None, " 10.0.0.5:8080 "), "http://10.0.0.5:8080");
        assert_eq!(base_url_from(None, "127.0.0.1:7878"), "http://127.0.0.1:7878");
    }

    #[test]
    fn oauth_https_disi_tabani_reddeder() {
        assert_eq!(oauth_base_or_msg("https://lara.ornek.com").unwrap(), "https://lara.ornek.com");
        let err = oauth_base_or_msg("http://127.0.0.1:12000").unwrap_err();
        assert!(err.contains("https"), "{err}");
        assert!(err.contains("http://127.0.0.1:12000"), "{err}");
        assert!(oauth_base_or_msg("http://lara.ornek.com").is_err());
    }

    #[test]
    fn safe_back_yalnizca_site_ici_yollari_kabul_eder() {
        assert_eq!(safe_back(Some("/reklamlar?q=kahve")), "/reklamlar?q=kahve");
        assert_eq!(safe_back(Some("  /viral  ")), "/viral");
        assert_eq!(safe_back(Some("//evil.example/x")), "/koleksiyon");
        assert_eq!(safe_back(Some("/\\evil.example")), "/koleksiyon");
        assert_eq!(safe_back(Some("https://evil.example")), "/koleksiyon");
        assert_eq!(safe_back(None), "/koleksiyon");
    }

    #[test]
    fn back_with_msg_sorgu_dizesini_bozmaz() {
        assert_eq!(back_with_msg("/viral", "ok"), "/viral?msg=ok");
        assert_eq!(back_with_msg("/reklamlar?q=kahve", "ok"), "/reklamlar?q=kahve&msg=ok");
        assert_eq!(back_with_msg("/a?q=1", "x y"), "/a?q=1&msg=x%20y");
    }

    #[test]
    fn truncate_karakter_sayisini_korur() {
        assert_eq!(truncate("kisa", 10), "kisa");
        assert_eq!(truncate("abc", 3), "abc");
        assert_eq!(truncate("şğüöçı", 3), "şğü…");
    }

    #[test]
    fn template_label_bilinen_ve_varsayilan() {
        assert_eq!(template_label("captions_only"), "Sadece Altyazi");
        assert_eq!(template_label("clean_9x16"), "Temiz 9:16 Dikey Kesim");
        assert_eq!(template_label("bilinmeyen"), "Hook + Altyazi + CTA");
    }

    #[test]
    fn mask_key_durumlari() {
        assert_eq!(mask_key("", false), "Anahtar kaydedilmedi");
        assert_eq!(mask_key("  ", false), "Anahtar kaydedilmedi");
        assert_eq!(mask_key("abcdefgh", true), "Ortam degiskeni kullaniliyor");
        assert_eq!(mask_key("  abcdefgh  ", false), "Kayitli (****efgh)");
        assert_eq!(mask_key("ab", false), "Kayitli (****ab)");
    }

    #[test]
    fn saved_payload_field_tipleri_okur() {
        let p = r#"{"title":"Baslik","views":1500,"score":2.9,"flag":true}"#;
        assert_eq!(saved_payload_field(p, "title"), Some("Baslik".into()));
        assert_eq!(saved_payload_field(p, "views"), Some("1500".into()));
        assert_eq!(saved_payload_field(p, "score"), Some("2".into()));
        assert_eq!(saved_payload_field(p, "flag"), None);
        assert_eq!(saved_payload_field(p, "yok"), None);
        assert_eq!(saved_payload_field("bozuk", "title"), None);
    }

    #[test]
    fn urlencode_turkce_ve_boslugu_kodlar() {
        assert_eq!(urlencode("a b"), "a%20b");
        assert_eq!(urlencode("ş"), "%C5%9F");
        assert_eq!(urlencode("a_b-c.d"), "a_b-c.d");
        assert_eq!(urlencode("50%"), "50%25");
    }

    #[test]
    fn host_only_port_ve_ipv6_soyar() {
        assert_eq!(host_only("127.0.0.1:7878"), "127.0.0.1");
        assert_eq!(host_only("[::1]:7878"), "::1");
        assert_eq!(host_only("LOCALHOST"), "localhost");
        assert_eq!(host_only(""), "");
    }

    #[test]
    fn host_allowed_ip_ve_loopback_serbest_alan_adi_degil() {
        assert!(is_ip_literal(&host_only("192.168.1.5:7878")));
        assert!(is_ip_literal("10.0.0.1"));
        assert!(is_ip_literal("::1"));
        assert!(!is_ip_literal("evil.example"));
        assert!(!is_ip_literal("localhost"));
    }

    #[test]
    fn origin_allowed_ayni_origin_ve_yok_durumlari() {
        let host = "127.0.0.1:7878";
        assert!(origin_allowed(Some("http://127.0.0.1:7878"), None, host));
        assert!(origin_allowed(None, Some("http://127.0.0.1:7878/projects"), host));
        assert!(origin_allowed(None, None, host));
        assert!(!origin_allowed(Some("https://evil.example"), None, host));
        assert!(!origin_allowed(None, Some("https://evil.example/x"), host));
        assert!(!origin_allowed(Some("null"), None, host));
        assert!(!origin_allowed(Some("http://evil.example"), Some("http://127.0.0.1:7878"), host));
    }

    #[test]
    fn same_host_port_ve_sema_farkini_yok_sayar() {
        assert!(same_host("http://localhost:7878/x", "localhost:7878"));
        assert!(same_host("https://lara.example.com", "lara.example.com:443"));
        assert!(!same_host("https://lara.example.com.evil.example", "lara.example.com"));
        assert!(!same_host("https://evil.example/?x=lara.example.com", "lara.example.com"));
    }
}
