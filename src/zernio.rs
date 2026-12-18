use crate::ui::{self, esc};
use axum::response::Html;
use serde_json::{json, Value};

fn key() -> Result<String, String> {
    std::env::var("ZERNIO_API_KEY")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
            std::fs::read_to_string(std::path::PathBuf::from(home).join(".zernio-key")).ok()
        })
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| "ZERNIO_API_KEY veya .zernio-key eksik.".into())
}

async fn read(c: &reqwest::Client, key: &str, path: &str) -> Result<Value, String> {
    let res = c
        .get(format!("https://zernio.com/api/v1/{path}"))
        .bearer_auth(key)
        .send()
        .await
        .map_err(|_| "Zernio bağlantısı kurulamadı.")?;
    if !res.status().is_success() {
        return Err(format!("Zernio HTTP {}", res.status()));
    }
    res.json()
        .await
        .map_err(|_| "Zernio yanıtı okunamadı.".into())
}

fn project(a: &Value, p: &Value) -> Result<Value, String> {
    let accounts:Vec<_>=a["accounts"].as_array().ok_or("Hesap listesi eksik")?.iter()
        .map(|v|json!({"id":v["_id"].as_str().or(v["id"].as_str()),"platform":v["platform"].as_str(),"username":v["username"].as_str(),"active":v["isActive"].as_bool()})).collect();
    let posts:Vec<_>=p["posts"].as_array().ok_or("Gönderi listesi eksik")?.iter().take(10)
        .map(|v|{
            let platforms:Vec<_>=v["platforms"].as_array().into_iter().flatten().filter_map(|x|x["platform"].as_str()).collect();
            json!({"platforms":platforms.join(", "),"status":v["status"].as_str(),"created":v["createdAt"].as_str(),
                "preview":v["content"].as_str().unwrap_or("").chars().take(120).collect::<String>()})
        }).collect();
    Ok(json!({"accounts":accounts,"posts":posts}))
}

pub async fn summary() -> Result<Value, String> {
    let key = key()?;
    let c = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "HTTP istemcisi başlatılamadı.")?;
    let (a, p) = tokio::try_join!(read(&c, &key, "accounts"), read(&c, &key, "posts?limit=10"))?;
    project(&a, &p)
}

pub async fn page(
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> ([(&'static str, &'static str); 1], Html<String>) {
    let mut body = String::from(
        "<h1>Zernio</h1><a href='/ayarlar'>Ayarlara dön</a><p>Instagram ve Facebook</p>",
    );
    if let Some(msg) = q.get("result") {
        body.push_str(&format!("<p class=card>{}</p>", esc(msg)));
    }
    match summary().await {
        Err(e) => body.push_str(&esc(&e)),
        Ok(data) => {
            body.push_str(&form(&data));
            for (group, title, fields) in [
                (
                    "accounts",
                    "Hesaplar",
                    &["platform", "username", "active"][..],
                ),
                (
                    "posts",
                    "Son 10 gönderi",
                    &["created", "platforms", "status", "preview"][..],
                ),
            ] {
                body.push_str(&format!("<h2>{title}</h2>"));
                for row in data[group].as_array().into_iter().flatten() {
                    let parts: Vec<_> = fields
                        .iter()
                        .map(|k| match &row[*k] {
                            Value::Bool(true) => "Aktif".to_string(),
                            Value::Bool(false) => "Pasif".to_string(),
                            v => esc(v.as_str().unwrap_or("—")),
                        })
                        .collect();
                    body.push_str(&format!("<p class='card'>{}</p>", parts.join(" · ")));
                }
            }
        }
    }
    (
        [("Cache-Control", "no-store")],
        Html(ui::page("Zernio", &body)),
    )
}

#[test]
fn metadata_only() {
    let d = project(
        &json!({"accounts":[{"username":"lara","token":"private"}]}),
        &json!({"posts":[{"content":"a","metadata":"private"}]}),
    )
    .unwrap();
    assert_eq!(d["accounts"][0]["username"], "lara");
    assert!(!d.to_string().contains("private"));
    assert!(project(&Value::Null, &Value::Null).is_err());
}
static TICKETS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
fn ticket() -> String {
    let id = uuid::Uuid::new_v4().to_string();
    let mut t = TICKETS.lock().unwrap();
    if t.len() >= 32 {
        t.remove(0);
    }
    t.push(id.clone());
    id
}
fn consume(id: &str) -> bool {
    let mut t = TICKETS.lock().unwrap();
    if let Some(i) = t.iter().position(|x| x == id) {
        t.swap_remove(i);
        true
    } else {
        false
    }
}
fn target(a: &Value) -> Option<String> {
    let p = a["platform"].as_str()?;
    if !matches!(p, "instagram" | "facebook") || a["active"] != true {
        return None;
    }
    Some(format!(
        "{} · {} · {}",
        p,
        a["username"].as_str()?,
        a["id"].as_str()?
    ))
}
fn form(data: &Value) -> String {
    let opts = data["accounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(target)
        .map(|x| format!("<option>{}</option>", esc(&x)))
        .collect::<String>();
    format!(
        r#"<form class="card" method="post" action="/zernio/publish" enctype="multipart/form-data" onsubmit="return confirm('Seçilen video şimdi Zernio’ya yüklenecek ve '+this.destination.value+' hesabında yayınlanacak. Onaylıyor musun?')">
 <h2>Video yayınla</h2><input type="hidden" name="ticket" value="{}">
 <label>Hesap<select required name="destination"><option value="">Hesap seç</option>{opts}</select></label>
 <label>Açıklama<textarea required name="caption" maxlength="2200"></textarea></label>
 <label>MP4 · en fazla 100 MB<input type="file" name="video" accept="video/mp4" required onchange="document.getElementById('preview').src=URL.createObjectURL(this.files[0])"></label>
 <video id="preview" controls style="display:block;max-height:360px;max-width:100%"></video>
 <label><input type="checkbox" name="approve" value="yes" required> Bu videonun seçtiğim hesapta hemen yayınlanmasını onaylıyorum.</label>
 <button class="btn">Şimdi yayınla</button></form>"#,
        ticket()
    )
}
fn payload(a: &Value, caption: &str, url: &str) -> Value {
    json!({"content":caption,"platforms":[{"platform":a["platform"],"accountId":a["id"]}],"mediaItems":[{"type":"video","url":url}],"publishNow":true})
}
async fn send(req: reqwest::RequestBuilder) -> Result<Value, String> {
    let res = req
        .send()
        .await
        .map_err(|_| "Yanıt alınamadı. Tekrar denemeden Zernio’yu kontrol et.")?;
    if !res.status().is_success() {
        return Err(format!(
            "Zernio HTTP {}. Tekrar denemeden durumu kontrol et.",
            res.status()
        ));
    }
    res.json()
        .await
        .map_err(|_| "Sonuç belirsiz. Zernio’yu kontrol et.".into())
}
async fn submit(mut m: axum::extract::Multipart) -> Result<String, String> {
    let mut dest = String::new();
    let mut caption = String::new();
    let mut video = None;
    let mut approved = false;
    let field = m
        .next_field()
        .await
        .map_err(|_| "Form okunamadı")?
        .ok_or("Eksik form")?;
    if field.name() != Some("ticket") || !consume(&field.text().await.map_err(|_| "Form geçersiz")?)
    {
        return Err("Formu yenile.".into());
    }
    while let Some(f) = m.next_field().await.map_err(|_| "Form okunamadı")? {
        match f.name() {
            Some("video") => video = Some(f.bytes().await.map_err(|_| "Video okunamadı")?),
            Some("caption") => caption = f.text().await.map_err(|_| "Açıklama okunamadı")?,
            Some("destination") => dest = f.text().await.map_err(|_| "Hesap okunamadı")?,
            Some("approve") => approved = f.text().await.unwrap_or_default() == "yes",
            _ => return Err("Geçersiz alan".into()),
        }
    }
    if !approved || caption.trim().is_empty() || caption.chars().count() > 2200 || dest.is_empty() {
        return Err("Onay, hesap veya açıklama eksik.".into());
    }
    let bytes = video.ok_or("Video seç")?;
    if bytes.len() > 100_000_000 || bytes.len() < 16 || &bytes[4..8] != b"ftyp" {
        return Err("Geçerli bir MP4 seç.".into());
    }
    transfer("https://zernio.com/api/v1", key()?, dest, caption, bytes).await
}
async fn transfer(
    base: &str,
    k: String,
    dest: String,
    caption: String,
    bytes: axum::body::Bytes,
) -> Result<String, String> {
    let c = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Bağlantı hatası")?;
    let data = project(
        &send(c.get(format!("{base}/accounts")).bearer_auth(&k)).await?,
        &json!({"posts":[]}),
    )?;
    let a = data["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| target(a).as_ref() == Some(&dest))
        .ok_or("Hesap aktif değil.")?;
    let post = |path: &str| c.post(format!("{base}/{path}")).bearer_auth(&k);
    let r = send(
        post("media/presign")
            .json(&json!({"filename":"reel.mp4","size":bytes.len(),"contentType":"video/mp4"})),
    )
    .await?;
    let url = |key: &str| {
        r[key]
            .as_str()
            .filter(|x| {
                x.starts_with("https://") || (cfg!(test) && x.starts_with("http://127.0.0.1:"))
            })
            .ok_or("Medya adresi geçersiz")
    };
    let public = url("publicUrl")?;
    c.put(url("uploadUrl")?)
        .header("Content-Type", "video/mp4")
        .body(bytes)
        .send()
        .await
        .ok()
        .filter(|x| x.status().is_success())
        .ok_or("Yükleme başarısız.")?;
    let result = send(post("posts").json(&payload(a, &caption, public))).await?;
    Ok(format!(
        "Zernio yanıtı · {} · {}. Tekrar göndermeden önce durumu kontrol et.",
        result["post"]["status"]
            .as_str()
            .unwrap_or("durum belirsiz"),
        result["post"]["_id"].as_str().unwrap_or("")
    ))
}
pub async fn publish(
    h: axum::http::HeaderMap,
    m: axum::extract::Multipart,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let addr = std::env::var("LARA_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".into());
    if !addr.starts_with("127.0.0.1:")
        || h.get("host").and_then(|x| x.to_str().ok()) != Some(&addr)
        || h.get("origin").and_then(|x| x.to_str().ok()) != Some(format!("http://{addr}").as_str())
    {
        return axum::http::StatusCode::FORBIDDEN.into_response();
    }
    let msg = submit(m).await.unwrap_or_else(|e| e);
    axum::response::Redirect::to(&format!("/zernio?result={}", crate::urlencode(&msg)))
        .into_response()
}
#[test]
fn publish_checks() {
    let id = ticket();
    assert!(consume(&id));
    assert!(!consume(&id));
    let mut a = json!({"platform":"instagram","id":"123","username":"lara","active":false});
    assert!(target(&a).is_none());
    a["active"] = json!(true);
    assert!(target(&a).is_some());
    let p = payload(&a, "test", "https://example.org/test.mp4");
    assert_eq!(p["platforms"][0]["accountId"], "123");
    assert_eq!(p["publishNow"], true);
    assert_eq!(p["mediaItems"][0]["type"], "video");
}

#[tokio::test]
async fn mock_upload_and_publish() {
    use axum::{
        routing::{get, post, put},
        Json, Router,
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let addr = base.clone();
    let app=Router::new()
.route("/accounts",get(||async {Json(json!({"accounts":[{"_id":"abc","username":"lara","platform":"instagram","isActive":true}]}))}))
.route("/media/presign",post(move |Json(v):Json<Value>|async move{
assert_eq!(v["contentType"],"video/mp4");Json(json!({"uploadUrl":format!("{addr}/upload"),"publicUrl":"https://example.org/video.mp4"}))
}))
.route("/upload",put(|h:axum::http::HeaderMap,b:axum::body::Bytes|async move{assert!(!h.contains_key("authorization"));assert_eq!(b.as_ref(),b"mock");}))
.route("/posts",post(|Json(v):Json<Value>|async move{
assert_eq!(v["platforms"][0]["accountId"],"abc");assert_eq!(v["mediaItems"][0]["url"],"https://example.org/video.mp4");assert_eq!(v["publishNow"],true);Json(json!({"post":{"status":"pending","_id":"mock123"}}))
}));
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let run = |dest: &str| {
        transfer(
            &base,
            "fake".into(),
            dest.to_owned(),
            "deneme".into(),
            axum::body::Bytes::from_static(b"mock"),
        )
    };
    assert!(run("wrong").await.is_err());
    let reply = run("instagram · lara · abc").await.unwrap();
    assert!(reply.contains("pending") && reply.contains("mock123"));
    task.abort();
}
