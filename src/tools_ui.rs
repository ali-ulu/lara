use crate::{collect, render, transcribe, ui, urlencode, AppState};
use axum::{
    extract::{Form, Multipart, Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use sqlx::SqlitePool;

#[derive(Deserialize)]
pub struct ToolsQuery {
    pub msg: Option<String>,
}

// ---------- Rakipler (Casusluk) ----------
#[derive(sqlx::FromRow)]
struct CompetitorRow {
    id: i64,
    platform: String,
    handle: String,
    niche: String,
    min_views: i64,
    last_checked_at: Option<String>,
}

#[derive(Deserialize)]
pub struct CompetitorForm {
    platform: String,
    handle: String,
    #[serde(default)]
    niche: String,
    #[serde(default)]
    min_views: Option<i64>,
}

pub async fn rakipler_page(State(st): State<AppState>, Query(q): Query<ToolsQuery>) -> Response {
    let mut rakip_db_warn: Option<String> = None;
    let comps = sqlx::query_as::<_, CompetitorRow>(
        "SELECT id, platform, handle, niche, min_views, last_checked_at FROM competitors ORDER BY id DESC",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        eprintln!("DB hatasi (rakip listesi): {e}");
        rakip_db_warn = Some(e.to_string());
        Vec::new()
    });

    let hits = sqlx::query_as::<_, (i64, String, String, String, Option<i64>, String)>(
        "SELECT id, platform, url, title, views, source FROM videos WHERE source LIKE 'spy:%' ORDER BY COALESCE(views, 0) DESC, id DESC LIMIT 50",
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_else(|e| {
        eprintln!("DB hatasi (rakip videolari): {e}");
        rakip_db_warn = Some(e.to_string());
        Vec::new()
    });

    let comp_html = if comps.is_empty() {
        r#"<p class="muted">Henuz takip edilen rakip yok.</p>"#.into()
    } else {
        comps
            .iter()
            .map(|c| {
                let checked = c.last_checked_at.as_deref().unwrap_or("henuz taranmadi");
                format!(
                    r#"<div class="card" style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px">
<div><span class="tag">{plat}</span> <strong>@{handle}</strong> <span class="muted">· Min {min} izlenme · {niche} · Son: {checked}</span></div>
<div class="row" style="margin-top:0">
<form class="inline" method="post" action="/rakipler/{id}/check"><button class="btn" type="submit">Kontrol Et</button></form>
<form class="inline" method="post" action="/rakipler/{id}/delete"><button class="btn btn-ghost danger" type="submit">Sil</button></form>
</div></div>"#,
                    plat = ui::esc(&c.platform),
                    handle = ui::esc(c.handle.trim_start_matches('@')),
                    min = c.min_views,
                    niche = if c.niche.is_empty() { "genel".into() } else { ui::esc(&c.niche) },
                    checked = ui::esc(checked),
                    id = c.id
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let hits_html = if hits.is_empty() {
        r#"<p class="muted">Henuz rakip videosu yakalanmadi.</p>"#.into()
    } else {
        let rows = hits
            .iter()
            .map(|(id, plat, url, title, views, src)| {
                let vdisp = views.map(|n| n.to_string()).unwrap_or_else(|| "—".into());
                let tdisp = if title.trim().is_empty() { url.as_str() } else { title.as_str() };
                format!(
                    r#"<tr><td><a class="video-link" href="{url}" target="_blank">{title}</a><br><span class="muted">{src}</span></td><td>{plat}</td><td>{vdisp}</td><td><a href="/viral/{id}">Detay</a> · <a href="/senaryo?video_id={id}">Uyarla</a></td></tr>"#,
                    url = ui::esc(url),
                    title = ui::esc(tdisp),
                    src = ui::esc(src),
                    plat = ui::esc(plat),
                    vdisp = vdisp,
                    id = id
                )
            })
            .collect::<Vec<_>>()
            .join("");
        format!(
            r#"<div class="table-wrap"><table><thead><tr><th>Video</th><th>Platform</th><th>Izlenme</th><th>Islem</th></tr></thead><tbody>{rows}</tbody></table></div>"#
        )
    };

    let msg = q
        .msg
        .as_ref()
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();

    let scan_all = if comps.is_empty() {
        String::new()
    } else {
        r#"<form method="post" action="/rakipler/check-all" style="margin-bottom:14px"><button class="btn" type="submit">Tum Rakipleri Tara</button></form>"#.into()
    };

    let banner = ui::persona_banner(
        "lara-scout.jpg",
        "Rakip Casusu · AI İstihbarat",
        "Lara rakip kanalları ve patlayan formatları takip ediyor",
        "Eşik üstü izlenen videoları yakala, kanca formüllerini çıkar ve tek tıkla senaryoya uyarla.",
        "Takip ettigim rakipleri kontrol et ve yeni viral videolari ozetle.",
    );

    let mut msg = msg;
    if let Some(e) = rakip_db_warn {
        msg = format!(r#"<div class="err-box">Veritabanindan rakip verileri okunamadi: {}</div>{}"#, ui::esc(&e), msg);
    }

    let body = format!(
        r#"<h1>Rakip Casusu</h1><p class="muted">Rakiplerin esik ustu izlenen videolarini yakala ve senaryoya uyarla</p>{banner}{msg}
<form method="post" action="/rakipler/add" class="card">
<div class="grid2">
<div><label>Platform</label><select name="platform"><option value="tiktok">TikTok</option><option value="instagram">Instagram</option></select></div>
<div><label>Kullanici Adi</label><input name="handle" required placeholder="@rakiphesap"></div>
<div><label>Nis</label><input name="niche" placeholder="Orn. kahve, e-ticaret"></div>
<div><label>Min. Izlenme Esigi</label><input name="min_views" type="number" value="100000"></div>
</div>
<div class="row"><button class="btn" type="submit">Takibe Al</button></div>
</form>
{scan_all}
<h2>Takip Edilen Rakipler</h2>{comp_html}
<h2>Yakalanan Viral Rakip Videolari</h2>{hits_html}"#
    );
    Html(ui::page("Rakip Casusu", &body)).into_response()
}

pub async fn rakipler_add(State(st): State<AppState>, Form(input): Form<CompetitorForm>) -> Response {
    let handle = input.handle.trim().trim_start_matches('@');
    if handle.is_empty() {
        return Redirect::to("/rakipler?msg=Kullanici%20adi%20gerekli").into_response();
    }
    let plat = if input.platform.trim() == "instagram" { "instagram" } else { "tiktok" };
    let min_views = input.min_views.unwrap_or(100_000).max(1_000);
    match sqlx::query(
        "INSERT INTO competitors (platform, handle, niche, min_views) VALUES (?, ?, ?, ?)",
    )
    .bind(plat)
    .bind(handle)
    .bind(input.niche.trim())
    .bind(min_views)
    .execute(&st.pool)
    .await
    {
        Ok(_) => Redirect::to("/rakipler?msg=Rakip%20takibe%20alindi").into_response(),
        Err(e) => {
            eprintln!("DB hatasi (rakip ekle): {e}");
            Redirect::to(&format!("/rakipler?msg={}", urlencode(&format!("Rakip eklenemedi: {e}")))).into_response()
        }
    }
}

pub async fn check_competitors_sync(
    pool: &SqlitePool,
    competitor_id: Option<i64>,
) -> Result<String, String> {
    let rows = if let Some(cid) = competitor_id {
        sqlx::query_as::<_, CompetitorRow>(
            "SELECT id, platform, handle, niche, min_views, last_checked_at FROM competitors WHERE id = ?",
        )
        .bind(cid)
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?
    } else {
        sqlx::query_as::<_, CompetitorRow>(
            "SELECT id, platform, handle, niche, min_views, last_checked_at FROM competitors ORDER BY id",
        )
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?
    };

    if rows.is_empty() {
        return Ok("Takip edilen rakip bulunamadi.".into());
    }

    let mut total_added = 0usize;
    let mut notes = Vec::new();
    for c in rows {
        match collect::check_competitor(pool, &c.platform, &c.handle, c.min_views, &c.niche).await {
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
                    .execute(pool)
                    .await;
                    if let Ok(res) = r {
                        added += res.rows_affected() as usize;
                    }
                }
                let _ = sqlx::query("UPDATE competitors SET last_checked_at = datetime('now') WHERE id = ?")
                    .bind(c.id)
                    .execute(pool)
                    .await;
                total_added += added;
                notes.push(format!("@{}: {added} yeni video", c.handle));
            }
            Err(e) => notes.push(format!("@{}: hata ({e})", c.handle)),
        }
    }
    Ok(format!("Toplam {total_added} video eklendi. {}", notes.join(" | ")))
}

pub async fn rakipler_check(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let msg = match check_competitors_sync(&st.pool, Some(id)).await {
        Ok(m) => m,
        Err(e) => e,
    };
    Redirect::to(&format!("/rakipler?msg={}", urlencode(&msg))).into_response()
}

pub async fn rakipler_check_all(State(st): State<AppState>) -> Response {
    let msg = match check_competitors_sync(&st.pool, None).await {
        Ok(m) => m,
        Err(e) => e,
    };
    Redirect::to(&format!("/rakipler?msg={}", urlencode(&msg))).into_response()
}

pub async fn rakipler_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    if let Err(e) = sqlx::query("DELETE FROM competitors WHERE id = ?")
        .bind(id)
        .execute(&st.pool)
        .await
    {
        eprintln!("DB hatasi (rakip sil): {e}");
    }
    Redirect::to("/rakipler").into_response()
}

// ---------- Ucretsiz Araclar: Yorum Balonu + Transkript ----------
pub async fn araclar_page(Query(q): Query<ToolsQuery>) -> Response {
    araclar_render(q.msg.as_deref(), None)
}

fn araclar_render(msg: Option<&str>, transcript_out: Option<&str>) -> Response {
    let msg_html = msg
        .map(|m| format!(r#"<div class="msg">{}</div>"#, ui::esc(m)))
        .unwrap_or_default();
    let tr_html = transcript_out
        .map(|t| {
            format!(
                r#"<div class="card"><h3>Cikarilan Transkript</h3><textarea id="trOut" rows="8">{}</textarea>
<div class="row"><button class="btn btn-ghost" type="button" onclick="navigator.clipboard.writeText(document.getElementById('trOut').value)">Kopyala</button></div></div>"#,
                ui::esc(t)
            )
        })
        .unwrap_or_default();

    let banner = ui::persona_banner(
        "lara-editor.jpg",
        "Stüdyo Araçları · AI Prodüksiyon",
        "Yorum balonları, Whisper transkript ve akıllı klip kesici",
        "Uzun videoları otomatik en vurucu 9:16 kesitlere böl veya transkript çıkarıp doğrudan kurguya gönder.",
        "Elimdeki uzun videodan kısa video kancaları ve içerik atomları çıkarmama yardım et.",
    );

    let body = format!(
        r#"<h1>Ücretsiz İçerik Araçları</h1>{banner}{msg_html}
<div class="grid2">
<div class="card">
<h2>Yorum Yanıt Balonu (PNG + Kurgu)</h2>
<label>Platform</label><select id="cPlat" onchange="drawBubble()"><option value="TikTok">TikTok</option><option value="Instagram">Instagram</option></select>
<label>Izleyici Kullanici Adi</label><input id="cUser" value="merve.yilmaz" oninput="drawBubble()">
<label>Yorum (max 140 karakter)</label><textarea id="cText" maxlength="140" oninput="drawBubble()">Bunu kendi kahve dukkanimda nasil uygularim?</textarea>
<label>Dil</label><select id="cLang" onchange="drawBubble()"><option value="tr">TR (yorumuna yanit)</option><option value="en">EN (Replying to)</option></select>
<label style="display:flex;align-items:center;gap:8px;font-weight:600"><input id="cVer" type="checkbox" checked onchange="drawBubble()" style="width:auto"> Onay Rozeti</label>
<div style="background:#1d1b16;padding:12px;border-radius:12px;margin-top:12px;text-align:center">
<canvas id="bubbleCanvas" width="874" height="423" style="width:100%;height:auto;display:block"></canvas>
</div>
<div class="row">
<button class="btn" type="button" onclick="downloadBubble()">Seffaf PNG Indir</button>
<button class="btn btn-ghost" type="button" onclick="sendToKurgu()">Kurguya Ekle &rarr;</button>
</div>
</div>

<div class="card">
<h2>Video / Ses Transkript Çıkarıcı</h2>
<p class="muted">Yerel MP4/MP3 dosyasi yukle (Groq/OpenAI Whisper) veya TikTok/Reels linki yapistir (ScrapeGraphAI).</p>
<form method="post" action="/araclar/transcript" enctype="multipart/form-data">
<label>Video veya Ses Dosyasi (opsiyonel)</label><input type="file" name="media" accept="video/*,audio/*">
<label>veya TikTok / Reels URL</label><input name="url" type="url" placeholder="https://www.tiktok.com/...">
<div class="row"><button class="btn" type="submit">Transkript Cikar</button></div>
</form>
</div>
</div>
{tr_html}
<div class="card">
<h2>Uzun Videodan Kısa Klip Kesici</h2>
<p class="muted">Uzun bir videoyu en vurucu kisa 9:16 kliplere bol ve dogrudan Kurgu Studyosu'na gonder.</p>
<form method="post" action="/araclar/clip" enctype="multipart/form-data">
<label>Uzun Video (MP4)</label><input type="file" name="video" accept="video/mp4,video/*" required>
<div class="grid2">
<div><label>Klip Sayisi</label><select name="clip_count"><option value="2">2 klip</option><option value="3" selected>3 klip</option><option value="4">4 klip</option><option value="5">5 klip</option></select></div>
<div><label>Secim Modu</label><select name="mode"><option value="ai">AI ile En Viral Anlari Sec (Whisper + Claude)</option><option value="chapters">Esit Bolumlere Ayir (API Anahtarsiz Hizli)</option></select></div>
</div>
<label style="display:inline-flex;align-items:center;gap:8px;margin-top:10px"><input type="checkbox" name="remove_silence" value="1" checked style="width:auto"> Konusma bosluklarini otomatik kes (Jump-Cut)</label>
<label>Odak / Hazir Zaman Damgali Not (opsiyonel)</label><textarea name="notes" placeholder="Orn. sadece fiyat itirazlarina odaklan veya hazir transkript yapistir"></textarea>
<div class="row"><button class="btn" type="submit">Klipleri Cikar ve Kurgula</button></div>
</form>
</div>
{bubble_js}"#,
        msg_html = msg_html,
        tr_html = tr_html,
        bubble_js = BUBBLE_JS
    );
    Html(ui::page("Araçlar", &body)).into_response()
}

const BUBBLE_JS: &str = r#"<script>
function drawBubble(){
  const cv=document.getElementById('bubbleCanvas'),ctx=cv.getContext('2d');
  ctx.clearRect(0,0,cv.width,cv.height);
  const user=(document.getElementById('cUser').value||'izleyici').replace(/^@/,'');
  const txt=document.getElementById('cText').value||'';
  const lang=document.getElementById('cLang').value;
  const ver=document.getElementById('cVer').checked;
  const plat=document.getElementById('cPlat').value;
  const x=24,y=24,w=826,h=375,r=42;
  ctx.fillStyle='#ffffff';
  ctx.beginPath();ctx.moveTo(x+r,y);ctx.lineTo(x+w-r,y);ctx.quadraticCurveTo(x+w,y,x+w,y+r);
  ctx.lineTo(x+w,y+h-r);ctx.quadraticCurveTo(x+w,y+h,x+w-r,y+h);ctx.lineTo(x+r,y+h);
  ctx.quadraticCurveTo(x,y+h,x,y+h-r);ctx.lineTo(x,y+r);ctx.quadraticCurveTo(x,y,x+r,y);ctx.closePath();ctx.fill();
  ctx.fillStyle='#c2410c';ctx.beginPath();ctx.arc(100,104,38,0,Math.PI*2);ctx.fill();
  ctx.fillStyle='#fff';ctx.font='bold 34px Segoe UI, sans-serif';ctx.textAlign='center';ctx.textBaseline='middle';
  ctx.fillText((user[0]||'L').toUpperCase(),100,106);
  ctx.textAlign='left';ctx.textBaseline='alphabetic';ctx.fillStyle='#6b7280';ctx.font='600 28px Segoe UI, sans-serif';
  const hdr=lang==='en'?('Replying to @'+user+' ('+plat+')'):('@'+user+' yorumuna yanit ('+plat+')');
  ctx.fillText(hdr,158,112);
  if(ver){
    const hw=ctx.measureText(hdr).width;
    ctx.fillStyle='#2563eb';ctx.beginPath();ctx.arc(174+hw,102,13,0,Math.PI*2);ctx.fill();
    ctx.strokeStyle='#fff';ctx.lineWidth=3.5;ctx.beginPath();ctx.moveTo(168+hw,102);ctx.lineTo(173+hw,107);ctx.lineTo(181+hw,97);ctx.stroke();
  }
  ctx.fillStyle='#111827';ctx.font='700 42px Segoe UI, sans-serif';
  const words=txt.split(/\s+/);let line='',ly=196;
  for(const wd of words){
    const test=line?(line+' '+wd):wd;
    if(ctx.measureText(test).width>740){ctx.fillText(line,64,ly);line=wd;ly+=56;}else{line=test;}
  }
  if(line)ctx.fillText(line,64,ly);
}
function downloadBubble(){
  const a=document.createElement('a');a.download='yorum-balonu.png';
  a.href=document.getElementById('bubbleCanvas').toDataURL('image/png');a.click();
}
function sendToKurgu(){
  const u=encodeURIComponent(document.getElementById('cUser').value);
  const t=encodeURIComponent(document.getElementById('cText').value);
  location.href='/kurgu?template=comment_reply&comment_author='+u+'&comment_text='+t;
}
drawBubble();
</script>"#;

pub async fn araclar_transcript(State(st): State<AppState>, mut fields: Multipart) -> Response {
    let mut url = String::new();
    let mut saved_path: Option<std::path::PathBuf> = None;

    while let Ok(Some(field)) = fields.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(_) => return (StatusCode::BAD_REQUEST, "Form okunamadi").into_response(),
        };
        if name == "url" {
            url = String::from_utf8_lossy(&bytes).trim().to_string();
        } else if name == "media" && !bytes.is_empty() {
            let tmp = render::data_dir()
                .join("tmp")
                .join(format!("tr_{}.bin", uuid::Uuid::new_v4()));
            let _ = tokio::fs::create_dir_all(render::data_dir().join("tmp")).await;
            if tokio::fs::write(&tmp, &bytes).await.is_ok() {
                saved_path = Some(tmp);
            }
        }
    }

    let result = if let Some(ref p) = saved_path {
        let r = transcribe::transcribe_media_timestamped(&st.pool, p).await;
        let _ = tokio::fs::remove_file(p).await;
        r
    } else if !url.is_empty() {
        collect::fetch_url_transcript(&st.pool, &url).await
    } else {
        Err("Lutfen bir medya dosyasi secin veya video linki girin.".into())
    };

    match result {
        Ok(txt) => araclar_render(Some("Transkript hazir."), Some(&txt)),
        Err(e) => araclar_render(Some(&e), None),
    }
}

pub async fn extract_short_clips(
    pool: &SqlitePool,
    long_filename: &str,
    clip_count: usize,
    mode: &str,
    remove_silence: bool,
    notes: &str,
) -> Result<Vec<i64>, String> {
    if !crate::is_safe_filename(long_filename) {
        return Err("Gecersiz dosya adi".into());
    }
    let long_path = render::uploads_dir().join(long_filename);
    let duration = render::probe_duration(&long_path).await?;
    if duration < 2.0 {
        return Err("Klip kesmek icin video en az 2 saniye olmali".into());
    }

    let count = clip_count.clamp(1, 5);
    let mut segments: Vec<(f64, f64, String, String, String)> = Vec::new();

    if mode == "chapters" {
        let step = duration / count as f64;
        let seg_len = step.min(45.0);
        for i in 0..count {
            let s = i as f64 * step;
            let e = (s + seg_len).min(duration);
            if e > s + 0.6 {
                segments.push((
                    s,
                    e,
                    format!("Bolum {}", i + 1),
                    String::new(),
                    "Devami icin takip et".into(),
                ));
            }
        }
    } else {
        let transcript = if notes.trim().chars().count() > 40 {
            notes.trim().to_string()
        } else {
            transcribe::transcribe_media_timestamped(pool, &long_path).await?
        };
        let llm = crate::llm::Llm::resolve(pool).await?;
        let system = "Sen kisa video kurgu editorusun. Verilen zaman damgali transkriptten TikTok/Reels icin en vurucu anlari sec. Sadece gecerli JSON dizisi don: [{\"start\":0.0,\"end\":30.0,\"hook\":\"...\",\"captions\":\"...\",\"cta\":\"...\"}]";
        let user = format!(
            "Toplam video suresi: {duration:.1} saniye.\nIstenen klip sayisi: {count}\nEk odak: {notes}\n\nTranskript:\n{transcript}"
        );
        let raw = llm.complete(system, &user, 1500).await?;
        let arr_val = raw
            .find('[')
            .zip(raw.rfind(']'))
            .and_then(|(s, e)| serde_json::from_str::<serde_json::Value>(&raw[s..=e]).ok());

        if let Some(serde_json::Value::Array(arr)) = arr_val {
            for item in arr.into_iter().take(count) {
                let s = item.get("start").and_then(|x| x.as_f64()).unwrap_or(0.0).clamp(0.0, duration);
                let e = item.get("end").and_then(|x| x.as_f64()).unwrap_or(0.0).clamp(0.0, duration);
                if e > s + 0.6 {
                    let hook = item.get("hook").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let caps = item.get("captions").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let cta = item.get("cta").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    segments.push((s, e, hook, caps, cta));
                }
            }
        }
        if segments.is_empty() {
            return Err("AI gecerli zaman araliklari secemedi; Esit Bolumler modunu deneyebilirsiniz.".into());
        }
    }

    let mut render_ids = Vec::with_capacity(segments.len());
    for (s, e, hook, caps, cta) in segments {
        let clip_fnm = render::slice_video_clip(&long_path, s, e).await?;
        let rid = crate::queue_render_job(
            pool,
            &clip_fnm,
            None,
            "hook_cta",
            &hook,
            &cta,
            &caps,
            "",
            "",
            false,
            remove_silence,
        )
        .await?;
        render_ids.push(rid);
    }
    // Kaynak uzun video kliplere aynalandi; artik gerek yok, sil.
    if let Err(e) = tokio::fs::remove_file(&long_path).await {
        eprintln!("Kaynak long video silinemedi ({}): {e}", long_path.display());
    }
    Ok(render_ids)
}

pub async fn araclar_clip(State(st): State<AppState>, mut fields: Multipart) -> Response {
    let mut video_name: Option<String> = None;
    let mut clip_count: usize = 3;
    let mut mode = String::from("ai");
    let mut remove_silence = false;
    let mut notes = String::new();

    while let Ok(Some(field)) = fields.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(_) => return (StatusCode::BAD_REQUEST, "Form verisi okunamadi").into_response(),
        };
        match name.as_str() {
            "video" if !bytes.is_empty() => {
                let fnm = format!("long_{}.mp4", uuid::Uuid::new_v4());
                if tokio::fs::write(render::uploads_dir().join(&fnm), &bytes)
                    .await
                    .is_err()
                {
                    return (StatusCode::INTERNAL_SERVER_ERROR, "Video kaydedilemedi").into_response();
                }
                video_name = Some(fnm);
            }
            "clip_count" => {
                if let Ok(n) = String::from_utf8_lossy(&bytes).trim().parse::<usize>() {
                    clip_count = n;
                }
            }
            "mode" => {
                let m = String::from_utf8_lossy(&bytes).trim().to_string();
                if !m.is_empty() {
                    mode = m;
                }
            }
            "remove_silence" => remove_silence = String::from_utf8_lossy(&bytes).trim() == "1",
            "notes" => notes = String::from_utf8_lossy(&bytes).trim().to_string(),
            _ => {}
        }
    }

    let Some(vname) = video_name else {
        return araclar_render(Some("Lutfen bir uzun video MP4 secin."), None);
    };

    match extract_short_clips(&st.pool, &vname, clip_count, &mode, remove_silence, &notes).await {
        Ok(ids) => Redirect::to(&format!(
            "/kurgu?msg={}%20kisa%20klip%20kurgu%20kuyruguna%20eklendi",
            ids.len()
        ))
        .into_response(),
        Err(e) => araclar_render(Some(&e), None),
    }
}

// ---------- Teleprompter ----------
pub async fn teleprompter_page(State(st): State<AppState>, Path(id): Path<i64>) -> Response {
    let s = sqlx::query_as::<_, (String, String)>(
        "SELECT title, body FROM scripts WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await
    .ok()
    .flatten();
    let Some((title, body)) = s else {
        return (StatusCode::NOT_FOUND, "Senaryo bulunamadi").into_response();
    };
    let html = format!(
        r#"<!doctype html>
<html lang="tr">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · Teleprompter</title>
<style>
body{{margin:0;background:#11100d;color:#faf8f5;font-family:"Segoe UI",system-ui,sans-serif;}}
.bar{{position:sticky;top:0;z-index:10;background:#1d1b16;padding:12px 20px;display:flex;gap:12px;align-items:center;flex-wrap:wrap;border-bottom:1px solid #333;}}
.bar button,.bar a{{background:#c2410c;color:#fff;border:0;border-radius:8px;padding:8px 14px;font:600 .9rem inherit;text-decoration:none;cursor:pointer;}}
.bar .ghost{{background:transparent;border:1px solid #555;}}
.cam{{position:fixed;top:64px;right:20px;width:210px;border-radius:12px;border:2px solid #c2410c;display:none;z-index:9;}}
.wrap{{max-width:780px;margin:0 auto;padding:140px 24px 60vh;line-height:1.55;font-size:40px;font-weight:600;white-space:pre-wrap;transition:transform .2s;}}
.mirrored{{transform:scaleX(-1);}}
</style>
</head>
<body>
<div class="bar">
<a class="ghost" href="/senaryo/{id}">&larr; Senaryo</a>
<button id="playBtn" onclick="togglePlay()">Baslat (Bosluk)</button>
<label>Hiz <input id="spd" type="range" min="1" max="10" value="3"></label>
<button class="ghost" onclick="chgSize(-4)">A-</button>
<button class="ghost" onclick="chgSize(4)">A+</button>
<button class="ghost" onclick="document.getElementById('promptText').classList.toggle('mirrored')">Aynala</button>
<button class="ghost" onclick="toggleCam()">Kamera Onizleme</button>
</div>
<video id="cam" class="cam" autoplay muted playsinline></video>
<div id="promptText" class="wrap">{text}</div>
<script>
let playing=false,timer=null,sz=40,stream=null;
function togglePlay(){{
  playing=!playing;
  document.getElementById('playBtn').textContent=playing?'Duraklat (Bosluk)':'Baslat (Bosluk)';
  if(playing){{timer=setInterval(()=>window.scrollBy(0,Number(document.getElementById('spd').value)),30);}}
  else{{clearInterval(timer);}}
}}
function chgSize(d){{sz=Math.max(22,Math.min(72,sz+d));document.getElementById('promptText').style.fontSize=sz+'px';}}
async function toggleCam(){{
  const v=document.getElementById('cam');
  if(stream){{stream.getTracks().forEach(t=>t.stop());stream=null;v.style.display='none';return;}}
  try{{stream=await navigator.mediaDevices.getUserMedia({{video:true}});v.srcObject=stream;v.style.display='block';}}
  catch(e){{alert('Kamera acilamadi: '+e.message);}}
}}
document.addEventListener('keydown',e=>{{if(e.code==='Space'){{e.preventDefault();togglePlay();}}}});
</script>
</body></html>"#,
        title = ui::esc(&title),
        id = id,
        text = ui::esc(&body)
    );
    Html(html).into_response()
}
