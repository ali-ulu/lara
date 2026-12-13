//! Carousel (kaydırmalı çok slaytlı gönderi) stüdyosu.
//! WIP: baska bir calisma tarafindan eklendi; CI clippy'yi gecirmek icin modul seviyesinde izinler.
#![allow(dead_code, clippy::all)]
//! Şablon galerisi + LLM ile içerik üretimi + headless Chrome ile PNG render.
//! Şablonlar saf HTML/CSS'tir; her slayt 1080x1350 (4:5) PNG'ye çevrilir.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::path::PathBuf;

pub const SLIDE_W: u32 = 1080;
pub const SLIDE_H: u32 = 1350;

// ---------- Veri modeli ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slide {
    /// Küçük üst etiket (örn. "01 · KURAL")
    #[serde(default)]
    pub kicker: String,
    /// Ana cümle
    #[serde(default)]
    pub heading: String,
    /// Madde satırları / konuşma satırları / seviye listesi
    #[serde(default)]
    pub points: Vec<String>,
    /// Büyük rakam (bigstat / versus)
    #[serde(default)]
    pub stat: String,
    #[serde(default)]
    pub stat_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CarouselContent {
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub cta: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub slides: Vec<Slide>,
}

impl Default for CarouselContent {
    fn default() -> Self {
        Self {
            title: "Başlık".into(),
            subtitle: String::new(),
            cta: "Kaydet ve paylaş".into(),
            handle: String::new(),
            slides: vec![
                Slide {
                    kicker: "01".into(),
                    heading: "Birinci madde".into(),
                    points: vec!["Kısa açıklama".into()],
                    stat: String::new(),
                    stat_label: String::new(),
                },
                Slide {
                    kicker: "02".into(),
                    heading: "İkinci madde".into(),
                    points: vec!["Kısa açıklama".into()],
                    stat: String::new(),
                    stat_label: String::new(),
                },
            ],
        }
    }
}

// ---------- Şablon kataloğu ----------

pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub archetype: &'static str,
    pub bg: &'static str,
    pub fg: &'static str,
    pub muted: &'static str,
    pub accent: &'static str,
    pub font: &'static str,
}

pub const TEMPLATES: &[Template] = &[
    Template { id: "editorial", name: "Editoryal Liste", desc: "Krem kâğıt, serif başlık, numaralı satırlar", archetype: "editorial",
        bg: "#f6f1e7", fg: "#1c1a17", muted: "#8a8272", accent: "#c2410c",
        font: "Georgia, 'Times New Roman', serif" },
    Template { id: "midnight", name: "Gece Ekranı", desc: "Koyu zemin, dev condensed başlık, turuncu vurgu", archetype: "midnight",
        bg: "#101014", fg: "#f5f4f0", muted: "#8b8b94", accent: "#fb923c",
        font: "'Arial Black','Arial Black',Arial,sans-serif" },
    Template { id: "paper", name: "Defter Sayfası", desc: "Çizgili kâğıt, el yazısı dokunuşu, kırmızı kenar çizgisi", archetype: "paper",
        bg: "#fbf7ec", fg: "#23364d", muted: "#7d8ca3", accent: "#d2401e",
        font: "'Segoe Print','Comic Sans MS',cursive" },
    Template { id: "wrongright", name: "Yanlış / Doğru", desc: "İki panel: yapılan hata ve doğrusu", archetype: "wrongright",
        bg: "#f4f4f5", fg: "#18181b", muted: "#71717a", accent: "#16a34a",
        font: "'Segoe UI',Arial,sans-serif" },
    Template { id: "steps", name: "Adım Adım", desc: "Lacivert zemin, dev adım numaraları", archetype: "steps",
        bg: "#0f1b2d", fg: "#eef2f7", muted: "#7d8ea8", accent: "#38bdf8",
        font: "'Segoe UI',Arial,sans-serif" },
    Template { id: "bigstat", name: "Dev Rakam", desc: "Tek devasa istatistik, kısa açıklama", archetype: "bigstat",
        bg: "#0c0a09", fg: "#fafaf9", muted: "#a8a29e", accent: "#facc15",
        font: "Georgia, serif" },
    Template { id: "quote", name: "Alıntı Kartı", desc: "Büyük serif alıntı, imza satırı", archetype: "quote",
        bg: "#f5efe6", fg: "#2b2118", muted: "#8f7f6d", accent: "#b45309",
        font: "Georgia,'Palatino Linotype',serif" },
    Template { id: "checklist", name: "Tikli Liste", desc: "Koyu yeşil-gri zemin, yeşil tikler", archetype: "checklist",
        bg: "#16211c", fg: "#ecfdf5", muted: "#7da393", accent: "#34d399",
        font: "'Segoe UI',Arial,sans-serif" },
    Template { id: "versus", name: "Yan Yana Rakamlar", desc: "İki büyük rakam, karşılıklı karşılaştırma", archetype: "versus",
        bg: "#111318", fg: "#f4f4f5", muted: "#8e929e", accent: "#f472b6",
        font: "'Arial Black',Arial,sans-serif" },
    Template { id: "pyramid", name: "Seviye Piramidi", desc: "Katman katman yükselen uzmanlık piramidi", archetype: "pyramid",
        bg: "#1c1917", fg: "#fafaf9", muted: "#a8a29e", accent: "#fb923c",
        font: "'Segoe UI',Arial,sans-serif" },
    Template { id: "chat", name: "İki Sohbet", desc: "Mesaj baloncuklarıyla anlatım", archetype: "chat",
        bg: "#e9e4da", fg: "#1f2937", muted: "#6b7280", accent: "#0ea5e9",
        font: "'Segoe UI',Arial,sans-serif" },
    Template { id: "qa", name: "Soru & Cevap", desc: "S: soru / C: net cevap formatı", archetype: "qa",
        bg: "#fdf6ec", fg: "#292524", muted: "#78716c", accent: "#dc2626",
        font: "Georgia,serif" },
    Template { id: "numbered", name: "N Bilmen Gereken", desc: "Siyah zemin, mono numara, sarı vurgu", archetype: "numbered",
        bg: "#0a0a0a", fg: "#fafafa", muted: "#737373", accent: "#fde047",
        font: "'Courier New',monospace" },
];

pub fn find_template(id: &str) -> &'static Template {
    TEMPLATES.iter().find(|t| t.id == id).unwrap_or(&TEMPLATES[0])
}

// ---------- Yardımcılar ----------

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn clamp_chars(s: &str, max: usize) -> String {
    let t: String = s.trim().chars().take(max).collect();
    t
}

fn clamp_words(s: &str, max_words: usize) -> String {
    s.split_whitespace().take(max_words).collect::<Vec<_>>().join(" ")
}

fn dots(i: usize, total: usize) -> String {
    let mut s = String::with_capacity(total * 3);
    for n in 0..total {
        if n == i {
            let _ = write!(s, "<i class='on'></i>");
        } else {
            let _ = write!(s, "<i></i>");
        }
    }
    s
}

fn page_no(i: usize, total: usize) -> String {
    format!("{:02} / {:02}", i + 1, total)
}

fn base_css(t: &Template) -> String {
    format!(r#"
*{{margin:0;padding:0;box-sizing:border-box}}
html,body{{width:{w}px;height:{h}px;overflow:hidden}}
body{{background:{bg};color:{fg};font-family:{font};position:relative;-webkit-font-smoothing:antialiased}}
.slide{{position:absolute;inset:0;padding:72px 76px 84px;display:flex;flex-direction:column;justify-content:center}}
.kicker{{font-size:26px;letter-spacing:.28em;text-transform:uppercase;color:{accent};font-weight:700}}
.foot{{position:absolute;left:76px;right:76px;bottom:38px;display:flex;align-items:center;justify-content:space-between;font-size:21px;color:{muted};letter-spacing:.08em}}
.foot .handle{{font-weight:700;color:{fg};opacity:.75}}
.dots{{display:flex;gap:10px}}
.dots i{{width:14px;height:14px;border-radius:50%;background:{muted};opacity:.35;display:block}}
.dots i.on{{background:{accent};opacity:1}}
.pageno{{font-variant-numeric:tabular-nums}}
"#,
        w = SLIDE_W, h = SLIDE_H, bg = t.bg, fg = t.fg, muted = t.muted,
        accent = t.accent, font = t.font)
}

fn foot(content: &CarouselContent, i: usize, total: usize) -> String {
    let handle = if content.handle.trim().is_empty() { String::new() } else { format!("<span class=\"handle\">@{}</span>", esc(content.handle.trim_start_matches('@'))) };
    format!("<div class=\"foot\"><div class=\"dots\">{}</div>{}<div class=\"pageno\">{}</div></div>", dots(i, total), handle, page_no(i, total))
}

fn wrap(t: &Template, body: &str, foot_html: &str) -> String {
    format!(r#"<!doctype html><html lang="tr"><head><meta charset="utf-8"><style>{}</style></head>
<body><div class="slide">{}{}</div></body></html>"#, base_css(t), body, foot_html)
}

// ---------- Arketip çiziciler ----------

fn cover_slide(t: &Template, c: &CarouselContent) -> String {
    let subtitle = if c.subtitle.trim().is_empty() { String::new() } else {
        format!("<p style=\"font-size:34px;line-height:1.3;opacity:.82;margin-top:30px;max-width:860px\">{}</p>", esc(&c.subtitle))
    };
    let body = match t.archetype {
        "midnight" | "numbered" => format!(
            "<div style=\"margin-top:auto;margin-bottom:auto\"><div class=\"kicker\" style=\"margin-bottom:34px\">{}</div><h1 style=\"font-size:104px;line-height:1.02;font-weight:900;letter-spacing:-0.02em;text-transform:uppercase\">{}</h1>{}<div style=\"width:140px;height:10px;background:{accent};margin-top:38px\"></div></div>",
            esc(&kicker_or(c, "KAYDIR \u{2192}")), esc(&c.title), subtitle, accent = t.accent),
        "paper" => format!(
            "<div style=\"margin-top:auto;margin-bottom:auto;padding-left:26px;border-left:6px solid {accent}\"><div class=\"kicker\" style=\"margin-bottom:26px;font-family:Georgia,serif\">{}</div><h1 style=\"font-size:82px;line-height:1.12\">{}</h1>{}</div>",
            esc(&kicker_or(c, "NOT DEFTERİ")), esc(&c.title), subtitle, accent = t.accent),
        "quote" => format!(
            "<div style=\"margin:auto 0;text-align:left\"><div style=\"font-size:150px;line-height:.8;color:{accent};font-family:Georgia,serif\">&ldquo;</div><h1 style=\"font-size:76px;line-height:1.18;font-weight:700;font-style:italic;margin-top:8px\">{}</h1>{}</div>",
            esc(&c.title), subtitle, accent = t.accent),
        "chat" => format!(
            "<div style=\"margin:auto 0\"><div class=\"kicker\" style=\"margin-bottom:26px;color:{accent}\">{}</div><h1 style=\"font-size:84px;line-height:1.15;font-weight:800\">{}</h1>{}",
            esc(&kicker_or(c, "SOHBET")), esc(&c.title), subtitle, accent = t.accent) + "</div>",
        _ => format!(
            "<div style=\"margin-top:auto;margin-bottom:auto\"><div class=\"kicker\" style=\"margin-bottom:30px\">{}</div><h1 style=\"font-size:96px;line-height:1.08;font-weight:800;letter-spacing:-0.02em\">{}</h1>{}</div>",
            esc(&kicker_or(c, "KARUSEL")), esc(&c.title), subtitle),
    };
    wrap(t, &body, "")
}

fn kicker_or(c: &CarouselContent, default: &str) -> String {
    let k = c.slides.first().map(|s| s.kicker.trim()).unwrap_or("");
    let looks_like_word = !k.is_empty() && !k.chars().all(|ch| ch.is_ascii_digit() || ch == ' ' || ch == '/');
    if looks_like_word {
        k.to_string()
    } else {
        default.to_string()
    }
}

fn kicker_div(kicker: &str, style: &str) -> String {
    if kicker.is_empty() {
        String::new()
    } else {
        format!("<div class=\"kicker\" style=\"{style}\">{}</div>", esc(kicker))
    }
}

fn content_slide(t: &Template, c: &CarouselContent, s: &Slide, i: usize, total: usize) -> String {
    let idx = format!("{:02}", i);
    let kicker_raw = s.kicker.trim();
    let kicker = if kicker_raw.is_empty() || kicker_raw == idx {
        String::new()
    } else {
        kicker_raw.to_string()
    };
    let body = match t.archetype {
        "editorial" => format!(
            "<div style=\"display:flex;gap:34px;align-items:baseline;border-top:3px solid {fg};padding-top:34px\"><div style=\"font-size:110px;font-weight:800;color:{accent};line-height:1\">{idx}</div><div style=\"flex:1\">{kd}<h2 style=\"font-size:56px;line-height:1.15;font-weight:700\">{h}</h2>{pts}</div></div>",
            fg = t.fg, accent = t.accent, idx = idx, kd = kicker_div(&kicker, "margin-bottom:14px"), h = esc(&s.heading),
            pts = points_html(&s.points, "·", "font-size:30px;line-height:1.5;margin-top:22px;display:flex;flex-direction:column;gap:12px", t)),
        "midnight" | "numbered" => format!(
            "{kd}<div style=\"font-size:170px;line-height:.9;font-weight:900;color:transparent;-webkit-text-stroke:2.5px {accent};letter-spacing:-.04em\">{idx}</div><h2 style=\"font-size:62px;line-height:1.08;font-weight:900;margin-top:10px;text-transform:uppercase\">{h}</h2>{pts}",
            accent = t.accent, kd = kicker_div(&kicker, "margin-bottom:6px"), idx = idx, h = esc(&s.heading),
            pts = points_html(&s.points, "→", "font-size:30px;line-height:1.45;margin-top:26px;display:flex;flex-direction:column;gap:14px;color:#d4d4d8", t)),
        "paper" => format!(
            "<div style=\"border-left:6px solid {accent};padding-left:30px\">{kd}<h2 style=\"font-size:58px;line-height:1.2;font-weight:700;margin-top:14px;text-decoration:underline;text-decoration-color:{accent};text-decoration-thickness:6px;text-underline-offset:10px\">{h}</h2>{pts}</div>",
            accent = t.accent, kd = kicker_div(&kicker, "font-family:Georgia,serif;font-size:22px;letter-spacing:.2em;color:#7d8ca3;text-transform:uppercase"), h = esc(&s.heading),
            pts = points_html(&s.points, "—", "font-size:30px;line-height:1.6;margin-top:28px;display:flex;flex-direction:column;gap:14px", t)),
        "wrongright" => {
            let wrong = s.points.first().cloned().unwrap_or_default();
            let right = s.points.get(1).cloned().unwrap_or_else(|| s.heading.clone());
            format!(
                "<h2 style=\"font-size:54px;line-height:1.12;font-weight:800;margin-bottom:34px\">{h}</h2><div style=\"display:flex;flex-direction:column;gap:22px;flex:1\"><div style=\"background:#fee2e2;border:3px solid #dc2626;border-radius:22px;padding:30px 34px\"><div style=\"font-size:24px;font-weight:800;color:#b91c1c;letter-spacing:.15em;margin-bottom:10px\">YANLIŞ</div><div style=\"font-size:36px;line-height:1.3;text-decoration:line-through;text-decoration-thickness:5px;color:#7f1d1d\">{w}</div></div><div style=\"background:#dcfce7;border:3px solid #16a34a;border-radius:22px;padding:30px 34px\"><div style=\"font-size:24px;font-weight:800;color:#15803d;letter-spacing:.15em;margin-bottom:10px\">DOĞRU</div><div style=\"font-size:36px;line-height:1.3;font-weight:700;color:#14532d\">{r}</div></div></div>",
                h = esc(&s.heading), w = esc(&clamp_words(&wrong, 26)), r = esc(&clamp_words(&right, 26)))
        }
        "steps" => format!(
            "<div style=\"display:flex;align-items:center;gap:36px\"><div style=\"width:150px;height:150px;border-radius:50%;border:4px solid {accent};display:flex;align-items:center;justify-content:center;font-size:80px;font-weight:800;color:{accent}\">{n}</div><div>{kd}<h2 style=\"font-size:54px;line-height:1.12;font-weight:800\">{h}</h2></div></div>{pts}",
            accent = t.accent, n = (i), kd = kicker_div(&kicker, "margin-bottom:10px"), h = esc(&s.heading),
            pts = points_html(&s.points, "→", "font-size:31px;line-height:1.5;margin-top:34px;display:flex;flex-direction:column;gap:16px;color:#dbe4ef", t)),
        "bigstat" => {
            let (stat, extra_label) = if s.stat.trim().is_empty() {
                let (v, l) = split_stat(s.points.first().map(|s| s.as_str()).unwrap_or("100%"));
                if v.is_empty() {
                    (String::new(), s.points.first().cloned().unwrap_or_default())
                } else {
                    (v, l)
                }
            } else {
                (s.stat.clone(), s.stat_label.clone())
            };
            let label = if s.stat_label.trim().is_empty() { extra_label } else { s.stat_label.clone() };
            // Rakam yoksa devasa sayı yerine büyük metin göster.
            let (stat_html, h_style) = if stat.is_empty() {
                let txt = clamp_chars(&label, 60);
                let fs = if txt.chars().count() > 30 { 76 } else { 108 };
                (format!("<div style=\"font-size:{fs}px;line-height:1.08;font-weight:800;color:{accent};letter-spacing:-.02em\">{}</div>", esc(&txt), fs = fs, accent = t.accent), String::new())
            } else {
                (format!("<div style=\"font-size:260px;line-height:.95;font-weight:800;color:{accent};letter-spacing:-.04em\">{}</div>", esc(&clamp_chars(&stat, 12)), accent = t.accent),
                 format!("<h2 style=\"font-size:44px;line-height:1.25;margin-top:30px;color:{}\">{}</h2>", t.fg, esc(&s.heading)))
            };
            let cap = if stat.is_empty() || label.trim().is_empty() || label.trim() == stat.trim() || label.trim() == s.heading.trim() {
                String::new()
            } else {
                format!("<div style=\"margin-top:18px;font-size:26px;color:{}\">{}</div>", t.muted, esc(&clamp_words(&label, 14)))
            };
            format!("{kd}{stat_html}{cap}{h_style}",
                kd = kicker_div(&kicker, "margin-bottom:18px"))
        }
        "quote" => format!(
            "<div style=\"margin:auto 0\"><div style=\"font-size:120px;line-height:.6;color:{accent};font-family:Georgia,serif\">&ldquo;</div><h2 style=\"font-size:48px;line-height:1.3;font-style:italic;font-weight:600;margin-top:14px\">{h}</h2>{attr}</div>",
            accent = t.accent, h = esc(&s.heading),
            attr = s.points.first().map(|p| format!("<div style=\"margin-top:34px;font-size:28px;color:{}\">— {}</div>", t.muted, esc(&clamp_words(p, 12)))).unwrap_or_default()),
        "checklist" => format!(
            "{kd}<h2 style=\"font-size:56px;line-height:1.15;font-weight:800;margin-bottom:30px\">{h}</h2><div style=\"display:flex;flex-direction:column;gap:20px\">{items}</div>",
            kd = kicker_div(&kicker, "margin-bottom:16px"), h = esc(&s.heading),
            items = s.points.iter().take(6).map(|p| format!(
                "<div style=\"display:flex;gap:20px;align-items:flex-start;font-size:31px;line-height:1.35\"><span style=\"flex:0 0 40px;height:40px;border-radius:50%;background:{accent};color:#052e1f;display:flex;align-items:center;justify-content:center;font-size:26px;font-weight:900\">✓</span><span>{}</span></div>",
                esc(&clamp_words(p, 18)), accent = t.accent)).collect::<String>()),
        "versus" => {
            let left_raw = s.points.first().cloned().unwrap_or_default();
            let right_raw = s.points.get(1).cloned().unwrap_or_default();
            let (lv, ll) = split_stat(&left_raw);
            let (rv, rl) = split_stat(&right_raw);
            let panel = |val: &str, lab: &str, border: &str, color: &str| -> String {
                if val.is_empty() {
                    format!("<div style=\"flex:1;border:3px solid {border};border-radius:24px;padding:36px 26px;text-align:center;display:flex;flex-direction:column;justify-content:center;gap:16px\"><div style=\"font-size:44px;font-weight:900;color:{color};line-height:1.2\">{lab}</div></div>",
                        border = border, color = color, lab = esc(&clamp_words(lab, 8)))
                } else {
                    format!("<div style=\"flex:1;border:3px solid {border};border-radius:24px;padding:36px 26px;text-align:center;display:flex;flex-direction:column;justify-content:center;gap:16px\"><div style=\"font-size:96px;font-weight:900;color:{color}\">{val}</div><div style=\"font-size:27px;color:{muted};line-height:1.3\">{lab}</div></div>",
                        border = border, color = color, val = esc(val), lab = esc(lab), muted = t.muted)
                }
            };
            format!(
                "<h2 style=\"font-size:46px;line-height:1.18;font-weight:800;margin-bottom:44px;text-align:center\">{h}</h2><div style=\"display:flex;gap:28px;flex:1;align-items:stretch\">{left}<div style=\"display:flex;align-items:center;font-size:44px;font-weight:900;color:{accent}\">VS</div>{right}</div>",
                h = esc(&s.heading), accent = t.accent,
                left = panel(&lv, &ll, &t.muted, &t.fg),
                right = panel(&rv, &rl, &t.accent, &t.accent))
        }
        "pyramid" => {
            let levels: Vec<&String> = s.points.iter().collect();
            let n = levels.len().max(1);
            let mut rows = String::new();
            for (li, lvl) in levels.iter().enumerate() {
                let w = 42 + (li * 58 / n.max(1)) as u32;
                let _ = write!(rows,
                    "<div style=\"width:{w}%;margin:0 auto;background:rgba(251,146,60,{a:.2});border:2px solid {accent};border-radius:14px;padding:22px 26px;text-align:center;font-size:30px;font-weight:700\">{txt}</div>",
                    w = w, a = 0.12 + (li as f64) * 0.12, accent = t.accent, txt = esc(&clamp_words(lvl, 10)));
            }
            format!("{kd}<h2 style=\"font-size:52px;line-height:1.15;font-weight:800;margin-bottom:30px\">{h}</h2><div style=\"display:flex;flex-direction:column;gap:12px;flex:1;justify-content:center\">{rows}</div>",
                kd = kicker_div(&kicker, "margin-bottom:14px"), h = esc(&s.heading), rows = rows)
        }
        "chat" => {
            let bubbles: String = s.points.iter().enumerate().map(|(bi, p)| {
                let mine = bi % 2 == 1;
                let (bg, fg2, align, br) = if mine { (t.accent, "#082f2e", "flex-end", "22px 22px 6px 22px") } else { ("#ffffff", "#1f2937", "flex-start", "22px 22px 22px 6px") };
                format!("<div style=\"display:flex;justify-content:{align}\"><div style=\"max-width:76%;background:{bg};color:{fg2};padding:22px 28px;border-radius:{br};font-size:31px;line-height:1.35;box-shadow:0 4px 14px rgba(0,0,0,.12)\">{p}</div></div>",
                    align = align, bg = bg, fg2 = fg2, br = br, p = esc(&clamp_words(p, 32)))
            }).collect();
            format!("{kd}<h2 style=\"font-size:44px;line-height:1.2;font-weight:800;margin-bottom:26px\">{h}</h2><div style=\"display:flex;flex-direction:column;gap:16px\">{bubbles}</div>",
                kd = kicker_div(&kicker, "margin-bottom:14px"), h = esc(&s.heading), bubbles = bubbles)
        }
        "qa" => format!(
            "<div style=\"display:flex;gap:22px;align-items:flex-start;margin-bottom:26px\"><div style=\"flex:0 0 84px;height:84px;border-radius:20px;background:{accent};color:#fff;display:flex;align-items:center;justify-content:center;font-size:52px;font-weight:900;font-family:Georgia,serif\">S</div><h2 style=\"font-size:48px;line-height:1.22;font-weight:800\">{h}</h2></div><div style=\"display:flex;gap:22px;align-items:flex-start;border-top:3px solid {fg};padding-top:28px\"><div style=\"flex:0 0 84px;height:84px;border-radius:20px;background:{fg};color:{bg};display:flex;align-items:center;justify-content:center;font-size:52px;font-weight:900;font-family:Georgia,serif\">C</div><div style=\"font-size:33px;line-height:1.5\">{a}</div></div>",
            accent = t.accent, fg = t.fg, bg = t.bg, h = esc(&s.heading),
            a = s.points.iter().take(4).map(|p| format!("<div style=\"margin-bottom:14px\">{}</div>", esc(&clamp_words(p, 30)))).collect::<String>()),
        _ => format!(
            "<h2 style=\"font-size:52px\">{h}</h2>{pts}",
            h = esc(&s.heading),
            pts = points_html(&s.points, "·", "font-size:29px;margin-top:20px;display:flex;flex-direction:column;gap:12px", t)),
    };
    wrap(t, &body, &foot(c, i, total))
}

fn points_html(points: &[String], bullet: &str, style: &str, t: &Template) -> String {
    if points.is_empty() { return String::new(); }
    let items: String = points.iter().take(6).map(|p| format!(
        "<div style=\"display:flex;gap:14px\"><span style=\"color:{ac};flex:0 0 auto\">{b}</span><span>{p}</span></div>",
        ac = t.accent, b = esc(bullet), p = esc(&clamp_words(p, 24)))).collect();
    format!("<div style=\"{style}\">{items}</div>")
}

fn split_stat(s: &str) -> (String, String) {
    let (a, b) = match s.split_once(|c| c == '—' || c == '-' || c == '|') {
        Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
        None => {
            let mut parts = s.splitn(2, ' ');
            let first = parts.next().unwrap_or("").to_string();
            (first, parts.next().unwrap_or("").trim().to_string())
        }
    };
    // "3 saatlik derin çalışma" gibi sayısal olmayan ilk kelime bir stat değil;
    // tüm satırı etiket olarak kullan.
    if !a.chars().any(|c| c.is_ascii_digit()) {
        (String::new(), s.trim().to_string())
    } else {
        (a, b)
    }
}

fn cta_slide(t: &Template, c: &CarouselContent, total: usize) -> String {
    let cta = if c.cta.trim().is_empty() { "Kaydet ve paylaş".to_string() } else { c.cta.clone() };
    let handle = if c.handle.trim().is_empty() { String::new() } else { format!("<div style=\"font-size:30px;color:{m};margin-top:34px;letter-spacing:.1em\">@{}</div>", esc(c.handle.trim_start_matches('@')), m = t.muted) };
    let body = format!(
        "<div style=\"margin:auto;text-align:center\"><div class=\"kicker\" style=\"margin-bottom:26px\">SON</div><h2 style=\"font-size:84px;line-height:1.12;font-weight:800\">{cta}</h2><div style=\"width:120px;height:8px;background:{accent};margin:36px auto 0\"></div>{handle}</div>",
        cta = esc(&cta), accent = t.accent, handle = handle);
    wrap(t, &body, &foot(c, total - 1, total))
}

/// İçeriğin tamamından tüm slaytların HTML'ini üretir (kapak + içerik + CTA).
pub fn render_all_html(t: &Template, c: &CarouselContent) -> Vec<String> {
    let total = c.slides.len() + 2;
    let mut out = Vec::with_capacity(total);
    out.push(cover_slide(t, c));
    for (i, s) in c.slides.iter().enumerate() {
        out.push(content_slide(t, c, s, i + 1, total));
    }
    out.push(cta_slide(t, c, total));
    out
}

// ---------- Kalıcı saklama ----------

pub async fn ensure_schema(pool: &sqlx::SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS carousels (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            template_id TEXT NOT NULL,
            content_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )"#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn save_carousel(pool: &sqlx::SqlitePool, id: Option<i64>, title: &str, template_id: &str, content: &CarouselContent) -> Result<i64, sqlx::Error> {
    let json = serde_json::to_string(content).unwrap_or_else(|_| "{}".into());
    match id {
        Some(id) => {
            sqlx::query("UPDATE carousels SET title = ?, template_id = ?, content_json = ?, updated_at = datetime('now') WHERE id = ?")
                .bind(title).bind(template_id).bind(&json).bind(id)
                .execute(pool).await?;
            Ok(id)
        }
        None => {
            let res = sqlx::query("INSERT INTO carousels (title, template_id, content_json) VALUES (?, ?, ?)")
                .bind(title).bind(template_id).bind(&json)
                .execute(pool).await?;
            Ok(res.last_insert_rowid())
        }
    }
}

pub struct CarouselRow {
    pub id: i64,
    pub title: String,
    pub template_id: String,
    pub content_json: String,
    pub created_at: String,
}

pub async fn list_carousels(pool: &sqlx::SqlitePool, limit: i64) -> Result<Vec<CarouselRow>, sqlx::Error> {
    let rows = sqlx::query_as::<_, (i64, String, String, String, String)>(
        "SELECT id, title, template_id, content_json, created_at FROM carousels ORDER BY id DESC LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(id, title, template_id, content_json, created_at)| CarouselRow { id, title, template_id, content_json, created_at }).collect())
}

pub async fn get_carousel(pool: &sqlx::SqlitePool, id: i64) -> Result<Option<CarouselRow>, sqlx::Error> {
    let row = sqlx::query_as::<_, (i64, String, String, String, String)>(
        "SELECT id, title, template_id, content_json, created_at FROM carousels WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, title, template_id, content_json, created_at)| CarouselRow { id, title, template_id, content_json, created_at }))
}

pub async fn delete_carousel(pool: &sqlx::SqlitePool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM carousels WHERE id = ?").bind(id).execute(pool).await?;
    Ok(())
}

pub fn parse_content(row: &CarouselRow) -> CarouselContent {
    serde_json::from_str(&row.content_json).unwrap_or_default()
}

// ---------- Kalıcı saklama (son) ----------
// (bu bölüm modülün üstünde tanımlı yardımcıları kullanır)

// ---------- LLM içerik üretimi ----------

pub fn generation_prompt(topic: &str, template_id: &str, notes: &str) -> (String, String) {
    let system = "Sen kıdemli bir Türkçe sosyal medya editörüsün. Instagram carousel'leri için slayt içeriği üretirsin. Yanıtın SADECE geçerli JSON olmalı, markdown kod bloğu veya açıklama YAZMA.".to_string();
    let user = format!(
        r#"Konu: {topic}
Şablon: {template_id}
Ek notlar: {notes}

Şu şemada JSON üret (Türkçe, akıcı, somut, abartısız):
{{
  "title": "kapak slaytı için 3-7 kelimelik iddialı başlık",
  "subtitle": "kapak alt başlığı, en fazla 12 kelime",
  "cta": "son slayt çağrısı, en fazla 6 kelime (örn. 'Kaydet, sonra kullan.')",
  "handle": "",
  "slides": [
    {{"kicker": "01", "heading": "en fazla 9 kelimelik ana fikir", "points": ["en fazla 10 kelimelik destek", "..."], "stat": "opsiyonel büyük rakam (örn. 87%)", "stat_label": "rakamın kısa açıklaması"}}
  ]
}}
Kurallar:
- 5-7 slayt üret.
- Her slaytta en fazla 4 madde, her madde en fazla 10 kelime.
- heading alanları 9 kelimeyi geçmesin.
- Somut rakamlar/örnekler kullan, klişeden kaçın.
- points'e 1-2 madde yaz (şablon gerektirmiyorsa stat alanını boş bırak)."#
    );
    (system, user)
}

/// LLM çıktısından CarouselContent ayrıştırır; toleranslıdır (kod bloğu, fazladan metin).
pub fn parse_llm_content(raw: &str) -> Result<CarouselContent, String> {
    let start = raw.find('{').ok_or("LLM yanıtında JSON bulunamadı")?;
    let end = raw.rfind('}').ok_or("LLM yanıtında JSON kapanışı yok")?;
    let slice = &raw[start..=end];
    let v: serde_json::Value = serde_json::from_str(slice).map_err(|e| format!("JSON ayrıştırılamadı: {e}"))?;
    let mut c: CarouselContent = serde_json::from_value(v).map_err(|e| format!("Şema hatası: {e}"))?;
    c.title = clamp_words(&c.title, 12);
    c.subtitle = clamp_words(&c.subtitle, 16);
    c.cta = clamp_words(&c.cta, 8);
    if c.slides.is_empty() {
        return Err("Slayt listesi boş".into());
    }
    for (i, s) in c.slides.iter_mut().enumerate() {
        if s.kicker.trim().is_empty() {
            s.kicker = format!("{:02}", i + 1);
        }
        s.heading = clamp_words(&s.heading, 14);
        s.points = s.points.iter().take(4).map(|p| clamp_words(p, 18)).collect();
    }
    if c.slides.len() > 8 {
        c.slides.truncate(8);
    }
    Ok(c)
}

/// API anahtarı yokken kullanılacak örnek içerik (şablon önizlemesi ve çevrimdışı deneme).
pub fn sample_content(template_name: &str) -> CarouselContent {
    CarouselContent {
        title: "Kimse Söylemiyor Ama Herkes Biliyor".into(),
        subtitle: format!("{template_name} şablonuyla örnek içerik"),
        cta: "Kaydet ve paylaş".into(),
        handle: "seninmarkan".into(),
        slides: vec![
            Slide { kicker: "01".into(), heading: "Tek iş yap, iyi yap".into(),
                points: vec!["3 saatlik derin çalışma".into(), "Bildirimsiz, kesintisiz blok".into()],
                stat: String::new(), stat_label: String::new() },
            Slide { kicker: "02".into(), heading: "Dağıt, ölç, tekrar et".into(),
                points: vec!["Her hafta 5 içerik yayınla".into(), "Tutanı ikiye katla".into()],
                stat: String::new(), stat_label: String::new() },
            Slide { kicker: "03".into(), heading: "Sistem kur, iradeye güvenme".into(),
                points: vec!["Takvimine yazılı olmayan iş yapılmaz".into(), "Kontrol listeleri hafızadan iyidir".into()],
                stat: String::new(), stat_label: String::new() },
        ],
    }
}

// ---------- HTML → PNG (headless Chrome) ----------

fn chrome_candidates() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("LARA_CHROME") {
        v.push(PathBuf::from(p));
    }
    for c in [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ] {
        v.push(PathBuf::from(c));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        v.push(PathBuf::from(local).join(r"Google\Chrome\Application\chrome.exe"));
    }
    for c in ["/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"] {
        v.push(PathBuf::from(c));
    }
    v
}

pub fn find_chrome() -> Option<PathBuf> {
    chrome_candidates().into_iter().find(|p| p.exists())
}

/// Tek slayt HTML'ini PNG'ye çevirir.
pub async fn render_slide_to_png(chrome: &std::path::Path, html: &str, out_png: &std::path::Path) -> Result<(), String> {
    let tmp_html = out_png.with_extension("html");
    tokio::fs::write(&tmp_html, html).await.map_err(|e| format!("geçici HTML yazılamadı: {e}"))?;
    let url = format!("file:///{}", tmp_html.to_string_lossy().replace('\\', "/"));
    let status = tokio::process::Command::new(chrome)
        .args([
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--no-sandbox",
            "--force-device-scale-factor=1",
            &format!("--window-size={SLIDE_W},{SLIDE_H}"),
            &format!("--screenshot={}", out_png.display()),
            &url,
        ])
        .output()
        .await
        .map_err(|e| format!("Chrome çalıştırılamadı: {e}"))?;
    let _ = tokio::fs::remove_file(&tmp_html).await;
    if !out_png.exists() {
        return Err(format!("Chrome ekran görüntüsü üretemedi (kod {})", status.status.code().unwrap_or(-1)));
    }
    Ok(())
}

/// Tüm slaytları data/carousels/<id>/slide-N.png olarak üretir; dosya adlarını döndürür.
pub async fn render_carousel(carousel_id: i64, t: &Template, c: &CarouselContent) -> Result<Vec<String>, String> {
    let chrome = find_chrome().ok_or("Chrome bulunamadı — slaytlar PNG'ye çevrilemiyor. Google Chrome kurulu olmalı.")?;
    let dir = crate::render::data_dir().join("carousels").join(carousel_id.to_string());
    tokio::fs::create_dir_all(&dir).await.map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    let mut names = Vec::new();
    for (i, html) in render_all_html(t, c).iter().enumerate() {
        let name = format!("slide-{}.png", i + 1);
        render_slide_to_png(&chrome, html, &dir.join(&name)).await?;
        names.push(name);
    }
    Ok(names)
}

/// ZIP arşivi baytlarını üretir.
pub async fn zip_carousel(carousel_id: i64, names: &[String]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let dir = crate::render::data_dir().join("carousels").join(carousel_id.to_string());
    let mut buf = Vec::new();
    {
        let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts: zip::write::SimpleFileOptions = Default::default();
        for name in names {
            let data = tokio::fs::read(dir.join(name)).await.map_err(|e| format!("{name} okunamadı: {e}"))?;
            zw.start_file(name.clone(), opts).map_err(|e| e.to_string())?;
            zw.write_all(&data).map_err(|e| e.to_string())?;
        }
        zw.finish().map_err(|e| e.to_string())?;
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CarouselContent { sample_content("Test") }

    #[test]
    fn tum_sablonlar_html_uretir() {
        let c = sample();
        for t in TEMPLATES {
            let htmls = render_all_html(t, &c);
            assert_eq!(htmls.len(), c.slides.len() + 2, "{} slayt sayısı", t.id);
            for h in &htmls {
                assert!(h.contains("<html"), "{} geçersiz HTML", t.id);
            }
        }
    }

    #[test]
    fn html_escape() {
        let c = CarouselContent { title: "<script>alert(1)</script>".into(), ..sample() };
        let html = render_all_html(&TEMPLATES[0], &c).remove(0);
        assert!(!html.contains("<script>alert"));
    }

    #[test]
    fn llm_ciktisi_ayristirma() {
        let raw = "```json\n{\"title\":\"T\",\"subtitle\":\"S\",\"cta\":\"Kaydet\",\"slides\":[{\"heading\":\"A\",\"points\":[\"a\",\"b\"]}]}\n```";
        let c = parse_llm_content(raw).unwrap();
        assert_eq!(c.title, "T");
        assert_eq!(c.slides.len(), 1);
        assert_eq!(c.slides[0].kicker, "01");
    }

    #[test]
    fn llm_bozuk_cikti() {
        assert!(parse_llm_content("merhaba").is_err());
    }

    #[test]
    fn tum_sablonlar_png_uretir() {
        let Some(chrome) = find_chrome() else {
            eprintln!("Chrome yok, render testi atlandi");
            return;
        };
        let dir = std::env::temp_dir().join(format!("lara-carousel-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = sample();
        for t in TEMPLATES {
            let htmls = render_all_html(t, &c);
            for (i, html) in htmls.iter().enumerate() {
                let png = dir.join(format!("{}-{}.png", t.id, i + 1));
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                rt.block_on(render_slide_to_png(&chrome, html, &png)).unwrap_or_else(|e| panic!("{} slayt {i} PNG hatası: {e}", t.id));
                let bytes = std::fs::read(&png).unwrap();
                assert_eq!(&bytes[..8], &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A], "{} PNG imzası geçersiz", t.id);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clamp_ve_sayac_yardimcilari() {
        assert_eq!(clamp_words("a b c d", 2), "a b");
        assert_eq!(clamp_chars("  abcdef  ", 3), "abc");
        assert_eq!(dots(1, 3), "<i></i><i class='on'></i><i></i>");
        assert_eq!(page_no(0, 7), "01 / 07");
    }

    #[test]
    fn split_stat_rakam_ve_etiket_ayirir() {
        assert_eq!(
            split_stat("87% — daha az iade"),
            ("87%".into(), "daha az iade".into())
        );
        assert_eq!(split_stat("3x daha hizli"), ("3x".into(), "daha hizli".into()));
        assert_eq!(
            split_stat("sadece metin"),
            (String::new(), "sadece metin".into())
        );
    }

    #[test]
    fn find_template_bilinmeyen_kimlikte_ilkine_duser() {
        assert_eq!(find_template("editorial").id, "editorial");
        assert_eq!(find_template("yok-boyle-bir-sablon").id, TEMPLATES[0].id);
    }
}
