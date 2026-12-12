// Şeffaf Glassmorphism Studio UI & Kaviyan tarzı AI karakter katmanı.

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn url_q(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "%20".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn active_section(title: &str) -> &'static str {
    if title == "Lara Asistan" {
        "asistan"
    } else if title == "Viral Arşiv" || title.starts_with("Video") {
        "viral"
    } else if title == "Rakip Casusu" {
        "rakipler"
    } else if title == "Senaryo Atölyesi" || title.starts_with("Senaryo") {
        "senaryo"
    } else if title == "Kurgu Stüdyosu" || title.starts_with("Kurgu") {
        "kurgu"
    } else if title == "Carousel Stüdyosu" || title.starts_with("Carousel") {
        "carousel"
    } else if title == "Koleksiyon" {
        "koleksiyon"
    } else if title == "Reklam Kütüphanesi" {
        "reklamlar"
    } else if title == "Araçlar" {
        "araclar"
    } else if title == "Paylaşımlarım" {
        "paylasimlar"
    } else if title == "Strateji" {
        "strateji"
    } else if title == "Ayarlar" {
        "ayarlar"
    } else {
        "projects"
    }
}

pub fn persona_banner(
    avatar: &str,
    role_badge: &str,
    heading: &str,
    tip: &str,
    prompt: &str,
) -> String {
    format!(
        r#"<div class="persona-banner">
  <div class="pb-left">
    <div class="pb-avatar-wrap">
      <img src="/assets/{avatar}" alt="{role_badge}" class="pb-avatar" loading="lazy">
      <span class="avatar-dot"></span>
    </div>
    <div class="pb-copy">
      <span class="role-chip">{role_badge}</span>
      <strong>{heading}</strong>
      <p class="muted" style="margin:4px 0 0;font-size:.88rem">{tip}</p>
    </div>
  </div>
  <a class="btn btn-glass" href="/asistan?prompt={enc_prompt}">Lara ile Konuşarak Yap &rarr;</a>
</div>"#,
        avatar = esc(avatar),
        role_badge = esc(role_badge),
        heading = esc(heading),
        tip = esc(tip),
        enc_prompt = url_q(prompt),
    )
}

fn nav_link(href: &str, key: &str, active: &str, icon: &str, label: &str, badge: &str) -> String {
    let cls = if key == active {
        "nav-link active"
    } else {
        "nav-link"
    };
    format!(
        r#"<a class="{cls}" href="{href}"><span class="nav-ico">{icon}</span><span>{label}</span>{badge}</a>"#
    )
}

pub fn page(title: &str, body: &str) -> String {
    let active = active_section(title);

    let nav_core = format!(
        "{}{}",
        nav_link(
            "/projects",
            "projects",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/></svg>"#,
            "Stüdyo Özeti",
            ""
        ),
        nav_link(
            "/asistan",
            "asistan",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>"#,
            "Lara AI Asistan",
            r#"<span class="pulse-dot" style="margin-left:auto"></span>"#
        )
    );

    let nav_discover = format!(
        "{}{}",
        nav_link(
            "/viral",
            "viral",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M13 2L3 14h9l-1 8 10-12h-9l1-8z"/></svg>"#,
            "Viral Arşiv",
            ""
        ),
        nav_link(
            "/rakipler",
            "rakipler",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/></svg>"#,
            "Rakip Casusu",
            ""
        )
    );

    let nav_produce = format!(
        "{}{}{}{}",
        nav_link(
            "/senaryo",
            "senaryo",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/></svg>"#,
            "Senaryo Atölyesi",
            ""
        ),
        nav_link(
            "/kurgu",
            "kurgu",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="23 7 16 12 23 17 23 7"/><rect x="1" y="5" width="15" height="14" rx="2"/></svg>"#,
            "Kurgu Stüdyosu",
            ""
        ),
        nav_link(
            "/carousel",
            "carousel",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="4" width="7" height="16" rx="1.5"/><rect x="14" y="4" width="7" height="16" rx="1.5"/></svg>"#,
            "Carousel Stüdyosu",
            ""
        ),
        nav_link(
            "/araclar",
            "araclar",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/></svg>"#,
            "İçerik Araçları",
            ""
        )
    );

    let nav_growth = format!(
        "{}{}{}{}{}",
        nav_link(
            "/paylasimlar",
            "paylasimlar",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8"/><polyline points="16 6 12 2 8 6"/><line x1="12" y1="2" x2="12" y2="15"/></svg>"#,
            "Paylaşımlar",
            ""
        ),
        nav_link(
            "/strateji",
            "strateji",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="18" y1="20" x2="18" y2="10"/><line x1="12" y1="20" x2="12" y2="4"/><line x1="6" y1="20" x2="6" y2="14"/></svg>"#,
            "Strateji",
            ""
        ),
        nav_link(
            "/koleksiyon",
            "koleksiyon",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/></svg>"#,
            "Koleksiyon",
            ""
        ),
        nav_link(
            "/reklamlar",
            "reklamlar",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 11v2a1 1 0 0 0 1 1h2l4 4V6L6 10H4a1 1 0 0 0-1 1z"/><path d="M16 9a4 4 0 0 1 0 6"/><path d="M18.5 6.5a8 8 0 0 1 0 11"/></svg>"#,
            "Reklam Kütüphanesi",
            ""
        ),
        nav_link(
            "/ayarlar",
            "ayarlar",
            active,
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09c-.66 0-1.25.4-1.51 1z"/></svg>"#,
            "Ayarlar",
            ""
        )
    );

    format!(
        r#"<!doctype html>
<html lang="tr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · Lara Studio</title>
<link rel="stylesheet" href="/static/app.css">
</head>
<body>
<div class="ambient-canvas" aria-hidden="true">
  <div class="orb orb-amber"></div>
  <div class="orb orb-bosphorus"></div>
  <div class="orb orb-rose"></div>
  <div class="ambient-grid"></div>
</div>
<div class="app-frame">
  <aside class="glass-sidebar">
    <a class="brand-lockup" href="/projects">
      <img src="/assets/lara-main.jpg" alt="Lara" class="brand-avatar">
      <div>
        <div class="brand-name">Lara Studio</div>
        <div class="brand-sub">VIRAL VIDEO OS</div>
      </div>
    </a>
    <div class="nav-group">
      <div class="nav-label">Komuta Merkezi</div>
      {nav_core}
    </div>
    <div class="nav-group">
      <div class="nav-label">Keşif &amp; İstihbarat</div>
      {nav_discover}
    </div>
    <div class="nav-group">
      <div class="nav-label">Üretim &amp; Stüdyo</div>
      {nav_produce}
    </div>
    <div class="nav-group">
      <div class="nav-label">Büyüme &amp; Sistem</div>
      {nav_growth}
    </div>
    <a class="sidebar-agent-card" href="/asistan">
      <img src="/assets/lara-director.jpg" alt="Lara AI">
      <div style="min-width:0">
        <div class="sac-title">Lara · Komuta Merkezi</div>
        <div class="sac-sub">4 uzman AI modülü</div>
      </div>
    </a>
  </aside>
  <div class="studio-shell">
    <header class="glass-topbar">
      <div class="crumb">
        <span class="crumb-root">Lara Stüdyo</span>
        <span class="crumb-sep">/</span>
        <span class="crumb-cur">{title}</span>
      </div>
      <div class="topbar-actions">
        <form method="get" action="/viral" class="top-search">
          <input name="q" type="search" placeholder="Viral hook, format veya konu ara...">
        </form>
        <span class="live-pill" title="Modül sayısı; çevrimiçi durumunu göstermez">4 AI Uzman Modülü</span>
        <button class="topbar-cmdk" type="button" onclick="window.__cmdkOpen && window.__cmdkOpen()" title="Komut paleti (Ctrl+K)">⌘K</button>
        <a class="btn btn-sm" href="/asistan">Lara'ya Sor</a>
      </div>
    </header>
    <main class="studio-main">
      <div class="container">
        {body}
      </div>
    </main>
  </div>
</div>
<div id="cmdk-overlay" class="cmdk-overlay" hidden>
  <div class="cmdk-panel" role="dialog" aria-label="Komut paleti">
    <input id="cmdk-input" class="cmdk-input" type="text" placeholder="Sayfa veya komut ara... (↑↓ seç, Enter çalıştır)" autocomplete="off">
    <div id="cmdk-list" class="cmdk-list"></div>
    <div class="cmdk-hint">⌘K / Ctrl+K ile aç · Esc ile kapat</div>
  </div>
</div>
<script>
(function () {{
  var cmds = [
    {{t:"Stüdyo Özeti", k:"proje pano özet", u:"/projects"}},
    {{t:"Lara AI Asistan", k:"sohbet yapay zeka", u:"/asistan"}},
    {{t:"Viral Arşiv", k:"viral video ara", u:"/viral"}},
    {{t:"Rakip Casusu", k:"rakip analiz", u:"/rakipler"}},
    {{t:"Senaryo Atölyesi", k:"senaryo yaz", u:"/senaryo"}},
    {{t:"Kurgu Stüdyosu", k:"video kurgu render", u:"/kurgu"}},
    {{t:"Carousel Stüdyosu", k:"karusel slayt png", u:"/carousel"}},
    {{t:"Koleksiyon", k:"kaydedilen favori", u:"/koleksiyon"}},
    {{t:"Reklam Kütüphanesi", k:"meta reklam rakip", u:"/reklamlar"}},
    {{t:"İçerik Araçları", k:"transcript kırp", u:"/araclar"}},
    {{t:"Paylaşımlar", k:"yayın gönderi", u:"/paylasimlar"}},
    {{t:"Strateji", k:"plan", u:"/strateji"}},
    {{t:"Ayarlar", k:"api anahtari hesap", u:"/ayarlar"}}
  ];
  var overlay = document.getElementById("cmdk-overlay");
  var input = document.getElementById("cmdk-input");
  var list = document.getElementById("cmdk-list");
  if (!overlay || !input || !list) return;
  var sel = 0, shown = [];
  function render() {{
    var q = input.value.trim().toLowerCase();
    shown = cmds.filter(function (c) {{
      return !q || (c.t + " " + c.k).toLowerCase().indexOf(q) >= 0;
    }});
    if (sel >= shown.length) sel = 0;
    list.innerHTML = shown.map(function (c, i) {{
      return '<a class="cmdk-item' + (i === sel ? " on" : "") + '" href="' + c.u + '">' + c.t + '</a>';
    }}).join("") || '<div class="cmdk-empty">Eşleşme yok</div>';
  }}
  function open() {{ overlay.hidden = false; input.value = ""; sel = 0; render(); input.focus(); }}
  function close() {{ overlay.hidden = true; }}
  document.addEventListener("keydown", function (e) {{
    if ((e.metaKey || e.ctrlKey) && (e.key === "k" || e.key === "K")) {{ e.preventDefault(); overlay.hidden ? open() : close(); return; }}
    if (overlay.hidden) return;
    if (e.key === "Escape") {{ close(); }}
    else if (e.key === "ArrowDown") {{ e.preventDefault(); if (shown.length) {{ sel = (sel + 1) % shown.length; render(); }} }}
    else if (e.key === "ArrowUp") {{ e.preventDefault(); if (shown.length) {{ sel = (sel - 1 + shown.length) % shown.length; render(); }} }}
    else if (e.key === "Enter") {{ if (shown[sel]) {{ window.location.href = shown[sel].u; }} }}
  }});
  input.addEventListener("input", function () {{ sel = 0; render(); }});
  overlay.addEventListener("click", function (e) {{ if (e.target === overlay) close(); }});
  window.__cmdkOpen = open;
}})();
// Uzun süren form gönderimlerinde (PNG üret, Kurguyu Başlat, Gönder) butona geri bildirim ver.
document.addEventListener("submit", function (e) {{
  var form = e.target;
  setTimeout(function () {{
    if (e.defaultPrevented) return;
    var btn = form.querySelector('button[type="submit"], button:not([type])');
    if (!btn) return;
    btn.disabled = true;
    btn.classList.add("is-loading");
    btn.setAttribute("aria-busy", "true");
    btn.textContent = "Çalışıyor";
  }}, 0);
}});
// Scroll-linked hero: baslik yukarı kacar, kart düzleşir (framer-motion yerine saf JS).
// prefers-reduced-motion için CSS media query devreye girer (transform:none !important).
(function () {{
  var scene = document.querySelector("[data-scroll-scene]");
  if (!scene) return;
  var title = scene.querySelector("[data-scroll-title]");
  var card = scene.querySelector("[data-scroll-card]");
  function draw() {{
    var vh = window.innerHeight || 1;
    var p = (window.pageYOffset || 0) / vh;
    p = p < 0 ? 0 : (p > 1 ? 1 : p);
    var mobile = window.innerWidth <= 768;
    var s0 = mobile ? 0.7 : 1.05;
    var s1 = mobile ? 0.9 : 1;
    if (title) title.style.transform = "translate3d(0," + (-60 * p).toFixed(2) + "px,0)";
    if (card) {{
      card.style.transform = "perspective(1000px) rotateX(" + (20 * (1 - p)).toFixed(2) + "deg) scale(" + (s0 + (s1 - s0) * p).toFixed(4) + ")";
    }}
  }}
  var queued = false;
  function schedule() {{
    if (queued) return;
    queued = true;
    requestAnimationFrame(function () {{
      queued = false;
      draw();
    }});
  }}
  window.addEventListener("scroll", schedule, {{ passive: true }});
  window.addEventListener("resize", schedule, {{ passive: true }});
  draw();
}})();
</script>
</body>
</html>"#,
        title = esc(title),
        body = body,
        nav_core = nav_core,
        nav_discover = nav_discover,
        nav_produce = nav_produce,
        nav_growth = nav_growth,
    )
}

pub const CSS: &str = r#"
:root {
  --bg: #080a10;
  --glass-bg: linear-gradient(145deg, rgba(255, 255, 255, 0.095) 0%, rgba(255, 255, 255, 0.032) 100%);
  --glass-bg-hover: linear-gradient(145deg, rgba(255, 255, 255, 0.14) 0%, rgba(255, 255, 255, 0.055) 100%);
  --glass-solid: rgba(15, 18, 28, 0.62);
  --glass-border: rgba(255, 255, 255, 0.15);
  --glass-border-strong: rgba(255, 255, 255, 0.28);
  --ink: #f8fafc;
  --muted: rgba(226, 232, 240, 0.68);
  --accent: #f97316;
  --accent-bright: #fb923c;
  --accent-soft: rgba(249, 115, 22, 0.18);
  --sky: #38bdf8;
  --live: #4ade80;
  --live-deep: #22c55e;
  --shadow-glass: 0 24px 52px -18px rgba(0, 0, 0, 0.6), inset 0 1px 0 rgba(255, 255, 255, 0.22);
  --radius: 20px;
}

* { box-sizing: border-box; }
html, body { min-height: 100%; }
body {
  margin: 0;
  background: var(--bg);
  color: var(--ink);
  font-family: "Inter", "Segoe UI", system-ui, -apple-system, sans-serif;
  line-height: 1.5;
  overflow-x: hidden;
  -webkit-font-smoothing: antialiased;
}

/* Katmanlı Arka Plan: İstanbul gün batımı amber + Boğaz mavisi refraksiyon küreleri */
.ambient-canvas {
  position: fixed;
  inset: 0;
  z-index: 0;
  overflow: hidden;
  pointer-events: none;
  background: radial-gradient(circle at 18% 12%, #1d1522 0%, #090c14 55%, #06080d 100%);
}
.orb {
  position: absolute;
  border-radius: 50%;
  filter: blur(95px);
  opacity: 0.72;
  animation: drift 18s ease-in-out infinite alternate;
}
.orb-amber {
  width: 560px; height: 560px;
  top: -140px; left: -120px;
  background: radial-gradient(circle, rgba(249, 115, 22, 0.42) 0%, rgba(234, 88, 12, 0.08) 65%, transparent 100%);
}
.orb-bosphorus {
  width: 640px; height: 640px;
  bottom: -180px; right: -120px;
  background: radial-gradient(circle, rgba(56, 189, 248, 0.34) 0%, rgba(37, 99, 235, 0.12) 65%, transparent 100%);
  animation-delay: -6s;
}
.orb-rose {
  width: 440px; height: 440px;
  top: 32%; right: 24%;
  background: radial-gradient(circle, rgba(244, 63, 94, 0.22) 0%, rgba(168, 85, 247, 0.12) 60%, transparent 100%);
  animation-delay: -11s;
}
.ambient-grid {
  position: absolute;
  inset: 0;
  background-image:
    linear-gradient(rgba(255, 255, 255, 0.025) 1px, transparent 1px),
    linear-gradient(90deg, rgba(255, 255, 255, 0.025) 1px, transparent 1px);
  background-size: 44px 44px;
  mask-image: radial-gradient(circle at 50% 35%, rgba(0,0,0,0.85), transparent 85%);
}
@keyframes drift {
  0% { transform: translate3d(0, 0, 0) scale(1); }
  100% { transform: translate3d(28px, -22px, 0) scale(1.08); }
}

/* Ana İskelet */
.app-frame {
  position: relative;
  z-index: 1;
  display: flex;
  min-height: 100vh;
}

.glass-sidebar {
  position: sticky;
  top: 0;
  height: 100vh;
  width: 266px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 20px 16px;
  background: linear-gradient(180deg, rgba(16, 19, 30, 0.68) 0%, rgba(11, 13, 21, 0.56) 100%);
  backdrop-filter: blur(28px) saturate(175%);
  -webkit-backdrop-filter: blur(28px) saturate(175%);
  border-right: 1px solid var(--glass-border);
  box-shadow: inset -1px 0 0 rgba(255, 255, 255, 0.06);
  overflow-y: auto;
}

.brand-lockup {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 10px 14px;
  text-decoration: none;
  color: var(--ink);
  border-bottom: 1px solid rgba(255, 255, 255, 0.09);
}
.brand-avatar {
  width: 44px; height: 44px;
  border-radius: 14px;
  object-fit: cover;
  border: 1.5px solid rgba(251, 146, 60, 0.7);
  box-shadow: 0 8px 20px rgba(249, 115, 22, 0.25);
}
.brand-name { font-weight: 800; font-size: 1.08rem; letter-spacing: -0.02em; }
.brand-sub { font-size: .68rem; font-weight: 700; letter-spacing: .12em; color: var(--accent-bright); }

.nav-group { display: flex; flex-direction: column; gap: 3px; }
.nav-label {
  font-size: .68rem;
  font-weight: 700;
  letter-spacing: .09em;
  text-transform: uppercase;
  color: rgba(226, 232, 240, 0.45);
  padding: 4px 10px;
}
.nav-link {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 12px;
  border-radius: 12px;
  text-decoration: none;
  color: rgba(248, 250, 252, 0.78);
  font-size: .9rem;
  font-weight: 600;
  border: 1px solid transparent;
  transition: all .18s ease;
}
.nav-ico { width: 17px; height: 17px; display: inline-flex; opacity: .78; }
.nav-ico svg { width: 17px; height: 17px; }
.nav-link:hover {
  color: #fff;
  background: rgba(255, 255, 255, 0.08);
  border-color: rgba(255, 255, 255, 0.12);
}
.nav-link.active {
  color: #fff;
  background: linear-gradient(135deg, rgba(249, 115, 22, 0.26), rgba(255, 255, 255, 0.09));
  border-color: rgba(251, 146, 60, 0.48);
  box-shadow: 0 10px 24px -12px rgba(249, 115, 22, 0.55), inset 0 1px 0 rgba(255, 255, 255, 0.2);
}
.nav-link.active .nav-ico { opacity: 1; color: var(--accent-bright); }

.sidebar-agent-card {
  margin-top: auto;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 16px;
  text-decoration: none;
  color: var(--ink);
  background: var(--glass-bg);
  border: 1px solid var(--glass-border);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.16);
  transition: transform .2s ease, border-color .2s ease;
}
.sidebar-agent-card:hover { transform: translateY(-2px); border-color: rgba(74, 222, 128, 0.5); }
.sidebar-agent-card img { width: 38px; height: 38px; border-radius: 11px; object-fit: cover; flex-shrink: 0; }
.sac-title { font-size: .82rem; font-weight: 700; display: flex; align-items: center; gap: 6px; }
.sac-sub { font-size: .75rem; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

.studio-shell { flex: 1; min-width: 0; display: flex; flex-direction: column; }

.glass-topbar {
  position: sticky;
  top: 14px;
  z-index: 20;
  margin: 14px 24px 0;
  padding: 10px 18px;
  border-radius: 18px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  background: rgba(15, 18, 28, 0.58);
  backdrop-filter: blur(26px) saturate(170%);
  -webkit-backdrop-filter: blur(26px) saturate(170%);
  border: 1px solid var(--glass-border);
  box-shadow: var(--shadow-glass);
}
.crumb { display: flex; align-items: center; gap: 8px; font-size: .88rem; white-space: nowrap; }
.crumb-root { color: var(--muted); font-weight: 600; }
.crumb-sep { color: rgba(255,255,255,0.3); }
.crumb-cur { font-weight: 700; color: #fff; }

.topbar-actions { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.top-search input {
  width: 240px;
  padding: 7px 13px;
  border-radius: 999px;
  font-size: .84rem;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(255, 255, 255, 0.14);
}
.live-pill {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 6px 12px;
  border-radius: 999px;
  font-size: .78rem;
  font-weight: 600;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(255, 255, 255, 0.14);
  color: var(--muted);
}
.pulse-dot {
  width: 8px; height: 8px;
  border-radius: 50%;
  background: var(--live);
  box-shadow: 0 0 10px var(--live);
  display: inline-block;
  flex-shrink: 0;
}

.studio-main { padding: 24px 24px 56px; }
.container { max-width: 1180px; margin: 0 auto; }

/* Tipografi & Cam Kartlar */
h1 { font-size: 1.85rem; font-weight: 800; letter-spacing: -0.03em; margin: 0 0 6px; }
h2 { font-size: 1.25rem; font-weight: 700; letter-spacing: -0.02em; margin: 22px 0 12px; }
h3 { font-size: 1.05rem; font-weight: 700; margin: 0 0 10px; }
.muted { color: var(--muted); margin-top: 0; }

.card {
  background: var(--glass-bg);
  backdrop-filter: blur(24px) saturate(165%);
  -webkit-backdrop-filter: blur(24px) saturate(165%);
  border: 1px solid var(--glass-border);
  border-radius: var(--radius);
  padding: 20px 22px;
  margin-bottom: 16px;
  box-shadow: var(--shadow-glass);
  transition: border-color .2s ease, transform .2s ease, background .2s ease;
}

.project-link { text-decoration: none; color: inherit; display: block; }
.project-link:hover .card {
  border-color: rgba(251, 146, 60, 0.55);
  background: var(--glass-bg-hover);
  transform: translateY(-2px);
}

/* Kaviyan Stili Persona Banner */
.persona-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
  padding: 14px 18px;
  margin-bottom: 18px;
  border-radius: 22px;
  background: linear-gradient(135deg, rgba(249, 115, 22, 0.14) 0%, rgba(255, 255, 255, 0.06) 55%, rgba(56, 189, 248, 0.11) 100%);
  backdrop-filter: blur(24px) saturate(170%);
  -webkit-backdrop-filter: blur(24px) saturate(170%);
  border: 1px solid rgba(255, 255, 255, 0.2);
  box-shadow: var(--shadow-glass);
}
.pb-left { display: flex; align-items: center; gap: 14px; flex: 1; min-width: 240px; }
.pb-avatar-wrap { position: relative; flex-shrink: 0; }
.pb-avatar {
  width: 66px; height: 66px;
  border-radius: 18px;
  object-fit: cover;
  border: 2px solid rgba(255, 255, 255, 0.35);
  box-shadow: 0 12px 24px -10px rgba(0, 0, 0, 0.65);
}
.avatar-dot {
  position: absolute;
  right: -3px; bottom: 2px;
  width: 13px; height: 13px;
  border-radius: 50%;
  background: var(--live);
  border: 2px solid #0e111a;
  box-shadow: 0 0 10px var(--live);
}
.role-chip {
  display: inline-block;
  font-size: .72rem;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: .07em;
  color: var(--accent-bright);
  background: rgba(249, 115, 22, 0.16);
  border: 1px solid rgba(251, 146, 60, 0.35);
  border-radius: 999px;
  padding: 2px 9px;
  margin-bottom: 4px;
}
.pb-copy strong { display: block; font-size: 1rem; }

/* Kaviyan Stili Inline Editorial Karakter Rozetleri */
.hero-glass {
  position: relative;
  overflow: hidden;
  padding: 28px;
  border-radius: 26px;
  background: linear-gradient(135deg, rgba(255, 255, 255, 0.11) 0%, rgba(255, 255, 255, 0.04) 55%, rgba(249, 115, 22, 0.11) 100%);
  backdrop-filter: blur(28px) saturate(180%);
  -webkit-backdrop-filter: blur(28px) saturate(180%);
  border: 1px solid rgba(255, 255, 255, 0.22);
  box-shadow: var(--shadow-glass);
  margin-bottom: 18px;
}
.hero-layout {
  display: grid;
  grid-template-columns: 1.45fr 0.85fr;
  gap: 24px;
  align-items: center;
}
.editorial-lead {
  font-size: clamp(1.35rem, 2.5vw, 2.05rem);
  font-weight: 800;
  line-height: 1.28;
  letter-spacing: -0.03em;
  margin: 8px 0 14px;
}
.inline-agent {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  vertical-align: middle;
  margin: 0 4px;
  border-radius: 12px;
  padding: 2px;
  background: rgba(255, 255, 255, 0.16);
  border: 1px solid rgba(255, 255, 255, 0.35);
  box-shadow: 0 10px 22px -8px rgba(0, 0, 0, 0.55);
  transform: rotate(-4deg);
  transition: transform .3s cubic-bezier(0.2, 0.9, 0.3, 1.2), border-color .2s ease;
}
.inline-agent.tilt-r { transform: rotate(4deg); }
.inline-agent img {
  width: 36px; height: 36px;
  border-radius: 10px;
  object-fit: cover;
  display: block;
}
.inline-agent:hover {
  transform: scale(1.22) rotate(0deg);
  border-color: var(--accent-bright);
  z-index: 3;
}
.hero-portrait-card {
  position: relative;
  border-radius: 22px;
  padding: 12px;
  background: rgba(10, 12, 20, 0.45);
  border: 1px solid rgba(255, 255, 255, 0.18);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22);
}
.hero-portrait-card img {
  width: 100%;
  aspect-ratio: 1 / 1;
  object-fit: cover;
  border-radius: 16px;
  display: block;
}
.hero-portrait-caption {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 4px 2px;
  font-size: .82rem;
}

/* Scroll-linked hero: baslik yukarı kacar, kart düzleşir */
.hero-layout [data-scroll-title] { will-change: transform; }
.hero-portrait-card[data-scroll-card] { transform-origin: 50% 0%; will-change: transform; }
@media (prefers-reduced-motion: reduce) {
  .hero-layout [data-scroll-title],
  .hero-portrait-card[data-scroll-card] { transform: none !important; }
}

/* Kaviyan "5 AI Uzman" Etkileşimli Sahne Kartı */
.agents-stage {
  position: relative;
  overflow: hidden;
  border-radius: 26px;
  background: linear-gradient(180deg, rgba(11, 14, 22, 0.78) 0%, rgba(14, 18, 28, 0.68) 100%);
  backdrop-filter: blur(26px) saturate(170%);
  -webkit-backdrop-filter: blur(26px) saturate(170%);
  border: 1px solid rgba(255, 255, 255, 0.16);
  box-shadow: 0 28px 60px -22px rgba(0, 0, 0, 0.7), inset 0 1px 0 rgba(255, 255, 255, 0.2);
  margin-bottom: 18px;
}
.agents-stage::before {
  content: "";
  position: absolute;
  left: 0; right: 0; bottom: 44px; height: 140px;
  background: radial-gradient(48% 100% at 50% 100%, rgba(74, 222, 128, 0.22) 0%, rgba(74, 222, 128, 0) 100%);
  pointer-events: none;
}
.agents-stage-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 22px 8px;
  font-size: .86rem;
  color: rgba(248, 250, 252, 0.85);
}
.agents-roster {
  position: relative;
  z-index: 1;
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 14px;
  padding: 14px 20px 24px;
}
.agent-figure {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  text-decoration: none;
  color: var(--ink);
  padding: 10px;
  border-radius: 20px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid rgba(255, 255, 255, 0.09);
  transition: transform .35s cubic-bezier(0.2, 0.9, 0.3, 1.2), border-color .2s ease, background .2s ease;
}
.agent-figure:hover {
  transform: translateY(-6px);
  background: rgba(255, 255, 255, 0.1);
  border-color: rgba(251, 146, 60, 0.55);
  z-index: 4;
}
.agent-figure img {
  width: 100%;
  aspect-ratio: 1 / 1;
  border-radius: 15px;
  object-fit: cover;
  display: block;
}
.agent-meta {
  width: 100%;
  text-align: center;
  padding-top: 9px;
}
.agent-meta strong { display: block; font-size: .88rem; }
.agent-meta span { font-size: .74rem; color: var(--muted); }
.agent-tooltip {
  position: absolute;
  left: 50%;
  bottom: 58px;
  transform: translateX(-50%) translateY(8px) scale(0.92);
  opacity: 0;
  pointer-events: none;
  min-width: 165px;
  padding: 10px 14px;
  border-radius: 16px;
  background: rgba(15, 18, 28, 0.9);
  backdrop-filter: blur(18px);
  -webkit-backdrop-filter: blur(18px);
  border: 1px solid rgba(255, 255, 255, 0.22);
  box-shadow: 0 16px 32px -12px rgba(0, 0, 0, 0.72), inset 0 1px 0 rgba(255, 255, 255, 0.16);
  transition: opacity .2s ease-out, transform .35s cubic-bezier(0.2, 0.9, 0.3, 1.2);
  text-align: left;
}
.agent-figure:hover .agent-tooltip {
  opacity: 1;
  transform: translateX(-50%) translateY(0) scale(1);
}
.agent-tooltip small { display: block; font-size: .7rem; color: var(--live); font-weight: 700; }
.agent-tooltip b { display: block; font-size: .84rem; color: #fff; margin-top: 2px; }
.agents-live-bar {
  position: relative;
  z-index: 1;
  background: linear-gradient(90deg, #16a34a 0%, #22c55e 50%, #4ade80 100%);
  color: #052e16;
  font-weight: 700;
  font-size: .86rem;
  text-align: center;
  padding: 11px 16px;
}

/* Kaviyan Bento Metrik Çerçevesi */
.bento-frame {
  padding: 9px;
  border-radius: 26px;
  background: rgba(255, 255, 255, 0.04);
  backdrop-filter: blur(18px);
  -webkit-backdrop-filter: blur(18px);
  border: 1px solid rgba(255, 255, 255, 0.1);
  margin-bottom: 18px;
}
.stats-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 10px;
}
.stat {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 14px;
  text-decoration: none;
  color: var(--ink);
  background: linear-gradient(160deg, rgba(255, 255, 255, 0.095) 0%, rgba(255, 255, 255, 0.03) 100%);
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 18px;
  padding: 16px 18px;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.18);
  transition: transform .2s ease, border-color .2s ease;
}
a.stat:hover { transform: translateY(-2px); border-color: rgba(251, 146, 60, 0.55); }
.stat-top { display: flex; align-items: center; gap: 8px; }
.stat-ico {
  width: 24px; height: 24px;
  border-radius: 8px;
  background: rgba(10, 12, 18, 0.68);
  border: 1px solid rgba(255, 255, 255, 0.16);
  display: inline-flex; align-items: center; justify-content: center;
  font-size: .74rem; color: var(--accent-bright);
}
.stat span {
  font-size: .73rem;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: .07em;
  color: var(--muted);
}
.stat strong {
  display: block;
  font-size: 1.9rem;
  font-weight: 800;
  letter-spacing: -0.03em;
  color: #fff;
}
.stat-foot {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid rgba(255, 255, 255, 0.08);
  font-size: .75rem;
  color: var(--muted);
}
.stat-foot::before {
  content: "";
  width: 6px; height: 6px;
  border-radius: 50%;
  background: var(--live);
  flex-shrink: 0;
}

/* Dashboard Sütunları & Akış */
.dash-columns {
  display: grid;
  grid-template-columns: 1.05fr 0.95fr;
  gap: 18px;
  align-items: start;
}
.feed-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 11px 0;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
}
.feed-item:last-child { border-bottom: 0; padding-bottom: 0; }
.feed-item a { color: #fff; text-decoration: none; font-weight: 600; }
.feed-item a:hover { color: var(--accent-bright); }

/* Butonlar & Formlar */
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  background: linear-gradient(135deg, #f97316 0%, #ea580c 100%);
  color: #fff;
  border: 1px solid rgba(255, 255, 255, 0.22);
  border-radius: 12px;
  padding: 10px 18px;
  font-size: .9rem;
  font-weight: 600;
  text-decoration: none;
  cursor: pointer;
  box-shadow: 0 10px 24px -10px rgba(249, 115, 22, 0.72), inset 0 1px 0 rgba(255, 255, 255, 0.3);
  transition: transform .16s ease, filter .16s ease;
}
.btn:hover { filter: brightness(1.08); transform: translateY(-1px); }
.btn-sm { padding: 8px 14px; font-size: .83rem; }
.btn-ghost {
  background: rgba(255, 255, 255, 0.07);
  color: var(--ink);
  border: 1px solid rgba(255, 255, 255, 0.18);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
}
.btn-ghost:hover { background: rgba(255, 255, 255, 0.13); }
.btn-glass {
  background: rgba(255, 255, 255, 0.14);
  color: #fff;
  border: 1px solid rgba(255, 255, 255, 0.28);
  box-shadow: 0 10px 24px -12px rgba(0, 0, 0, 0.45), inset 0 1px 0 rgba(255, 255, 255, 0.25);
}
.btn-glass:hover { background: rgba(249, 115, 22, 0.28); border-color: rgba(251, 146, 60, 0.65); }
.btn.is-loading, .btn:disabled { opacity: .75; cursor: progress; pointer-events: none; }
.btn.is-loading::after { content: "…"; animation: btn-pulse 1.1s ease-in-out infinite; }
@keyframes btn-pulse { 0%, 100% { opacity: .35; } 50% { opacity: 1; } }

label { display: block; font-weight: 600; font-size: .88rem; margin: 14px 0 6px; color: rgba(248, 250, 252, 0.9); }
input:not([type]), input[type=text], input[type=url], input[type=number], input[type=search], input[type=password], textarea, select {
  width: 100%;
  padding: 10px 13px;
  border: 1px solid rgba(255, 255, 255, 0.16);
  border-radius: 12px;
  font: inherit;
  color: var(--ink);
  background: rgba(8, 10, 18, 0.52);
  backdrop-filter: blur(12px);
  outline: none;
  transition: border-color .16s ease, box-shadow .16s ease;
}
input:focus, textarea:focus, select:focus {
  border-color: rgba(251, 146, 60, 0.78);
  box-shadow: 0 0 0 3px rgba(249, 115, 22, 0.2);
}
input::placeholder, textarea::placeholder { color: rgba(226, 232, 240, 0.42); }
select option { background: #101420; color: #f8fafc; }
input[type=checkbox] { width: auto; accent-color: var(--accent); }
input[type=file] { padding: 8px 0; font: inherit; width: 100%; color: var(--muted); }
textarea { min-height: 110px; resize: vertical; }

.row { display: flex; gap: 12px; align-items: center; margin-top: 18px; flex-wrap: wrap; }
.tag {
  background: var(--accent-soft);
  color: #fed7aa;
  border: 1px solid rgba(251, 146, 60, 0.35);
  border-radius: 999px;
  padding: 3px 10px;
  font-size: .78rem;
  font-weight: 600;
  display: inline-block;
}
.tag.done, .tag.success, .tag.published { background: rgba(34, 197, 94, 0.18); color: #bbf7d0; border-color: rgba(74, 222, 128, 0.4); }
.tag.failed, .tag.danger { background: rgba(239, 68, 68, 0.2); color: #fecaca; border-color: rgba(248, 113, 113, 0.45); }
.tag.queued, .tag.processing, .tag.warning { background: rgba(245, 158, 11, 0.2); color: #fde68a; border-color: rgba(251, 191, 36, 0.4); }
.danger { color: #fca5a5 !important; }
form.inline { display: inline; }

.table-wrap { overflow-x: auto; -webkit-overflow-scrolling: touch; max-width: 100%; }
.table-wrap table { min-width: 620px; }
table {
  width: 100%;
  border-collapse: collapse;
  background: var(--glass-bg);
  backdrop-filter: blur(24px) saturate(165%);
  -webkit-backdrop-filter: blur(24px) saturate(165%);
  border: 1px solid var(--glass-border);
  border-radius: var(--radius);
  overflow: hidden;
  box-shadow: var(--shadow-glass);
}
th, td { text-align: left; padding: 12px 15px; border-bottom: 1px solid rgba(255, 255, 255, 0.08); font-size: .91rem; }
th {
  background: rgba(255, 255, 255, 0.06);
  font-size: .76rem;
  text-transform: uppercase;
  letter-spacing: .06em;
  color: var(--muted);
}
tr:last-child td { border-bottom: 0; }
a.video-link { color: #fdba74; text-decoration: none; font-weight: 600; }
a.video-link:hover { text-decoration: underline; }

.msg {
  background: rgba(249, 115, 22, 0.16);
  border: 1px solid rgba(251, 146, 60, 0.42);
  color: #ffedd5;
  padding: 11px 15px;
  border-radius: 14px;
  margin-bottom: 16px;
  backdrop-filter: blur(16px);
}
.err-box {
  background: rgba(220, 38, 38, 0.18);
  border: 1px solid rgba(248, 113, 113, 0.45);
  color: #fee2e2;
  padding: 11px 15px;
  border-radius: 14px;
  margin-bottom: 16px;
  white-space: pre-wrap;
}

/* AI Asistan Sohbet & Uzman Seçici */
.persona-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
  margin-bottom: 16px;
}
.persona-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  gap: 8px;
  padding: 12px 10px;
  border-radius: 18px;
  cursor: pointer;
  color: var(--ink);
  background: var(--glass-bg);
  backdrop-filter: blur(20px);
  border: 1px solid var(--glass-border);
  transition: all .2s ease;
  font: inherit;
}
.persona-card img { width: 58px; height: 58px; border-radius: 15px; object-fit: cover; border: 1.5px solid rgba(255,255,255,0.28); }
.persona-card strong { font-size: .82rem; display: block; }
.persona-card span { font-size: .72rem; color: var(--muted); }
.persona-card:hover, .persona-card.active {
  border-color: rgba(251, 146, 60, 0.72);
  background: linear-gradient(145deg, rgba(249, 115, 22, 0.22), rgba(255, 255, 255, 0.08));
  transform: translateY(-2px);
}

.chat {
  display: flex;
  flex-direction: column;
  gap: 14px;
  max-height: 58vh;
  overflow-y: auto;
  padding: 20px;
}
.msg-row { display: flex; align-items: flex-end; gap: 10px; max-width: 86%; }
.msg-row.ai { align-self: flex-start; }
.msg-row.user { align-self: flex-end; flex-direction: row-reverse; }
.msg-avatar {
  width: 38px; height: 38px;
  border-radius: 12px;
  object-fit: cover;
  border: 1.5px solid rgba(251, 146, 60, 0.65);
  flex-shrink: 0;
}
.bubble {
  padding: 12px 16px;
  border-radius: 18px;
  white-space: normal;
  line-height: 1.5;
  font-size: .93rem;
}
.bubble-user {
  background: linear-gradient(135deg, rgba(249, 115, 22, 0.85), rgba(234, 88, 12, 0.78));
  color: #fff;
  border: 1px solid rgba(255, 255, 255, 0.25);
  border-bottom-right-radius: 4px;
  box-shadow: 0 12px 26px -14px rgba(249, 115, 22, 0.8);
}
.msg-attachment { display: block; max-width: 260px; max-height: 320px; border-radius: 12px; margin-bottom: 8px; border: 1px solid rgba(255, 255, 255, 0.35); object-fit: cover; }
.bubble-ai .msg-attachment { border-color: rgba(148, 163, 184, 0.4); }
.attach-chip { font-size: .74rem; color: var(--muted); border: 1px solid var(--glass-border); border-radius: 999px; padding: 4px 10px; cursor: pointer; white-space: nowrap; max-width: 180px; overflow: hidden; text-overflow: ellipsis; display: inline-block; vertical-align: middle; }
.bubble-ai {
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid rgba(255, 255, 255, 0.16);
  color: var(--ink);
  border-bottom-left-radius: 4px;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.14);
}
.bubble-sender { font-size: .72rem; font-weight: 700; color: var(--accent-bright); margin-bottom: 4px; }
.chat-form { display: flex; gap: 10px; margin-top: 12px; align-items: center; }

.script-body { white-space: pre-wrap; font-family: inherit; margin: 0; color: rgba(248, 250, 252, 0.92); }
.grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
.pill {
  display: inline-block;
  background: rgba(255, 255, 255, 0.07);
  border: 1px solid rgba(255, 255, 255, 0.15);
  border-radius: 999px;
  padding: 6px 13px;
  font-size: .82rem;
  font-weight: 600;
  cursor: pointer;
  color: var(--ink);
  transition: all .16s ease;
}
.pill:hover { border-color: var(--accent-bright); background: rgba(249, 115, 22, 0.2); color: #fff; }
.beat-row { display: flex; gap: 12px; padding: 10px 0; border-bottom: 1px solid rgba(255, 255, 255, 0.08); }
.beat-row:last-child { border-bottom: 0; }
.filter-bar { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; margin-bottom: 14px; }
.filter-bar input, .filter-bar select { width: auto; min-width: 120px; }

@media (max-width: 960px) {
  .app-frame { flex-direction: column; }
  .glass-sidebar {
    position: relative; height: auto; width: 100%;
    flex-direction: row; flex-wrap: wrap; align-items: center; padding: 12px 16px; gap: 10px;
    border-right: 0; border-bottom: 1px solid var(--glass-border);
  }
  .brand-lockup { border-bottom: 0; padding: 4px 8px; }
  .nav-group { flex-direction: row; flex-wrap: wrap; align-items: center; }
  .nav-label, .sidebar-agent-card { display: none; }
  .glass-topbar { margin: 12px 14px 0; top: 8px; }
  .top-search input { width: 160px; }
  .studio-main { padding: 16px 14px 40px; }
  .hero-layout, .dash-columns, .grid2 { grid-template-columns: 1fr; }
  .agents-roster, .persona-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}

@media (max-width: 640px) {
  .glass-topbar { flex-wrap: wrap; padding: 8px 12px; gap: 8px; row-gap: 6px; }
  .top-search { display: none; }
  .live-pill { display: none; }
  .crumb-cur { max-width: 46vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .topbar-actions { gap: 6px; }
  .topbar-actions .btn { padding: 6px 12px; font-size: .82rem; }
  .studio-main { padding: 12px 8px 40px; }
}

/* ---------- Carousel Stüdyosu ---------- */
.btn-danger { background: rgba(239, 68, 68, 0.16); border: 1px solid rgba(248, 113, 113, 0.45); color: #fecaca; }
.btn-danger:hover { background: rgba(239, 68, 68, 0.32); }

/* ---------- ⌘K Komut Paleti ---------- */
.cmdk-overlay { position: fixed; inset: 0; z-index: 200; background: rgba(4, 6, 12, 0.72); backdrop-filter: blur(6px); display: flex; align-items: flex-start; justify-content: center; padding-top: 14vh; }
.cmdk-overlay[hidden] { display: none; }
.cmdk-panel { width: min(560px, 92vw); background: rgba(15, 18, 28, 0.96); border: 1px solid var(--glass-border-strong); border-radius: 18px; box-shadow: var(--shadow-glass); overflow: hidden; }
.cmdk-input { width: 100%; border: 0; border-bottom: 1px solid var(--glass-border); background: transparent; padding: 18px 20px; font-size: 1.02rem; color: var(--ink); outline: none; }
.cmdk-list { max-height: 46vh; overflow-y: auto; padding: 8px; }
.cmdk-item { display: block; padding: 11px 14px; border-radius: 10px; color: var(--ink); text-decoration: none; font-size: .95rem; }
.cmdk-item.on, .cmdk-item:hover { background: var(--accent-soft); }
.cmdk-empty { padding: 16px; color: var(--muted); font-size: .9rem; }
.cmdk-hint { padding: 9px 16px; font-size: .74rem; color: var(--muted); border-top: 1px solid var(--glass-border); letter-spacing: .04em; }
.topbar-cmdk { cursor: pointer; font-size: .78rem; padding: 6px 11px; border: 1px solid var(--glass-border); border-radius: 9px; color: var(--muted); background: transparent; font-family: inherit; }
.topbar-cmdk:hover { color: var(--ink); border-color: var(--glass-border-strong); }
.stack { display: flex; flex-direction: column; }
.stack .row { margin-top: 14px; }
.tpl-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 12px; margin-top: 14px; }
.tpl-card { display: flex; flex-direction: column; gap: 6px; text-align: left; padding: 14px 16px; border-radius: 14px; border: 1px solid rgba(148, 163, 184, 0.28); background: rgba(15, 23, 42, 0.45); color: inherit; cursor: pointer; transition: border-color .15s, transform .15s; font: inherit; }
.tpl-card:hover { border-color: rgba(251, 146, 60, 0.6); transform: translateY(-2px); }
.tpl-card.sel { border-color: var(--accent); box-shadow: 0 0 0 1px rgba(251, 146, 60, 0.5) inset; }
.tpl-card strong { font-size: .95rem; }
.tpl-card span { font-size: .8rem; line-height: 1.35; }
.slide-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 14px; margin-top: 6px; }
.slide-frame { margin: 0; }
.slide-frame iframe { width: 100%; aspect-ratio: 4 / 5; border: 1px solid rgba(148, 163, 184, 0.3); border-radius: 12px; background: #fff; display: block; }
.slide-frame figcaption { font-size: .75rem; color: var(--muted); text-align: center; margin-top: 6px; letter-spacing: .08em; }
.png-row { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 12px; margin-top: 10px; }
.png-row img { width: 100%; border-radius: 12px; border: 1px solid rgba(148, 163, 184, 0.3); display: block; }
.png-row a { display: block; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_hero_runtime_present() {
        let html = page(
            "Test",
            "<section data-scroll-scene><div data-scroll-title></div><div data-scroll-card></div></section>",
        );
        assert!(html.contains("data-scroll-scene"));
        assert!(html.contains("perspective(1000px)"));
        assert!(html.contains("prefers-reduced-motion"));
        assert!(html.contains("requestAnimationFrame"));
        assert!(CSS.contains("prefers-reduced-motion"));
        assert!(CSS.contains("[data-scroll-card]"));
    }
}
