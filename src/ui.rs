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
            ""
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
<div class="app-frame">
  <aside class="glass-sidebar">
    <a class="brand-lockup" href="/projects">
      <div class="brand-wordmark">Lara Studio</div>
      <div class="brand-meta">
        <img src="/assets/lara-main.jpg" alt="Lara" class="brand-avatar">
        <div class="brand-sub">Viral video stüdyosu</div>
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
          <input name="q" type="search" placeholder="Viral ara">
        </form>
        <span class="live-pill" title="Kurulu uzman modülü sayısı">4 modül</span>
        <button class="topbar-cmdk" type="button" onclick="window.__cmdkOpen && window.__cmdkOpen()" title="Komut paleti (Ctrl+K)">⌘K</button>
        <a class="btn btn-sm btn-ghost" href="/asistan">Lara'ya Sor</a>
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
    var s0 = mobile ? 0.99 : 1.02;
    var s1 = 1;
    if (title) title.style.transform = "translate3d(0," + (-20 * p).toFixed(2) + "px,0)";
    if (card) {{
      card.style.transform = "perspective(1000px) rotateX(" + (6 * (1 - p)).toFixed(2) + "deg) scale(" + (s0 + (s1 - s0) * p).toFixed(4) + ")";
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
  --bg: #0c0b0a;
  --surface: #151412;
  --surface-2: #1c1a17;
  --line: rgba(255, 255, 255, 0.07);
  --line-2: rgba(255, 255, 255, 0.14);
  --ink: #f0ede8;
  --muted: #9a938a;
  --accent: #dd7a41;
  --accent-hover: #e78d5a;
  --accent-ink: #160d06;
  --accent-soft: rgba(221, 122, 65, 0.12);
  --live: #86b06f;
  --radius: 10px;
  --radius-sm: 8px;
  --ease: cubic-bezier(.2, .7, .3, 1);
  --mono: ui-monospace, "SF Mono", "JetBrains Mono", Menlo, monospace;
}

@font-face {
  font-family: "Michroma";
  src: url("/assets/michroma.woff2") format("woff2");
  font-weight: 400;
  font-style: normal;
  font-display: swap;
}

* { box-sizing: border-box; }
a { color: var(--ink); text-decoration: none; }
a:hover { color: var(--accent); }
html, body { min-height: 100%; }
body {
  margin: 0;
  background: var(--bg);
  color: var(--ink);
  font-family: "Inter", "Segoe UI", system-ui, -apple-system, sans-serif;
  font-size: 15px;
  line-height: 1.55;
  overflow-x: hidden;
  -webkit-font-smoothing: antialiased;
}

/* İskelet */
.app-frame {
  display: flex;
  min-height: 100vh;
}

.glass-sidebar {
  position: sticky;
  top: 0;
  height: 100vh;
  width: 248px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 20px;
  padding: 20px 12px;
  background: #0e0d0c;
  border-right: 1px solid var(--line);
  overflow-y: auto;
}

.brand-lockup {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 10px;
  padding: 4px 8px 16px;
  text-decoration: none;
  color: var(--ink);
  border-bottom: 1px solid var(--line);
}
.brand-avatar {
  width: 24px; height: 24px;
  border-radius: 6px;
  object-fit: cover;
}
.brand-meta { display: flex; align-items: center; gap: 8px; }
.brand-wordmark {
  font-family: "Michroma", "Inter", system-ui, sans-serif;
  font-size: 19px;
  font-weight: 400;
  line-height: 1.1;
  letter-spacing: 0.01em;
  color: var(--ink);
}
.brand-sub { font-size: 12px; font-weight: 400; letter-spacing: 0; color: var(--muted); }

.nav-group { display: flex; flex-direction: column; gap: 2px; }
.nav-label {
  font-size: 12px;
  font-weight: 500;
  letter-spacing: 0;
  color: var(--muted);
  padding: 0 10px;
  margin: 16px 0 6px;
}
.nav-label:first-child { margin-top: 0; }
.nav-link {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 34px;
  padding: 0 10px;
  border-radius: var(--radius-sm);
  text-decoration: none;
  color: #c9c3bb;
  font-size: 14px;
  font-weight: 450;
  transition: background .15s var(--ease), color .15s var(--ease);
}
.nav-ico { width: 16px; height: 16px; display: inline-flex; color: var(--muted); }
.nav-ico svg { width: 16px; height: 16px; }
.nav-link:hover { color: var(--ink); background: var(--surface); }
.nav-link.active {
  color: var(--ink);
  background: var(--surface);
  box-shadow: inset 2px 0 0 var(--accent);
}
.nav-link.active .nav-ico { color: var(--accent); }

.sidebar-agent-card {
  margin-top: auto;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px;
  border-radius: var(--radius-sm);
  text-decoration: none;
  color: var(--ink);
  border: 1px solid var(--line);
  transition: border-color .15s var(--ease);
}
.sidebar-agent-card:hover { border-color: var(--line-2); }
.sidebar-agent-card img { width: 32px; height: 32px; border-radius: 6px; object-fit: cover; flex-shrink: 0; }
.sac-title { font-size: 13px; font-weight: 500; }
.sac-sub { font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

.studio-shell { flex: 1; min-width: 0; display: flex; flex-direction: column; }

.glass-topbar {
  position: sticky;
  top: 0;
  z-index: 20;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 24px;
  background: var(--bg);
  border-bottom: 1px solid var(--line);
}
.crumb { display: flex; align-items: center; gap: 8px; font-size: 13px; white-space: nowrap; }
.crumb-root { color: var(--muted); font-weight: 400; }
.crumb-sep { color: #4a4540; }
.crumb-cur { font-weight: 500; color: var(--ink); }

.topbar-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.top-search input {
  width: 220px;
  padding: 7px 11px;
  border-radius: var(--radius-sm);
  font-size: 13px;
  background: var(--surface);
  border: 1px solid var(--line);
}
.live-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 0;
  font-size: 12px;
  font-weight: 400;
  color: var(--muted);
  font-family: var(--mono);
  letter-spacing: .02em;
}
.pulse-dot {
  width: 6px; height: 6px;
  border-radius: 50%;
  background: var(--live);
  display: inline-block;
  flex-shrink: 0;
}

.studio-main { padding: 24px 24px 56px; }
.container { max-width: 1120px; margin: 0 auto; }

/* Tipografi */
h1 { font-size: 1.6rem; font-weight: 600; letter-spacing: -0.01em; margin: 0 0 8px; }
h2 { font-size: 1.15rem; font-weight: 600; letter-spacing: 0; margin: 24px 0 12px; }
h3 { font-size: 1rem; font-weight: 600; margin: 0 0 8px; }
.muted { color: var(--muted); margin-top: 0; }

.card {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: var(--radius);
  padding: 20px;
  margin-bottom: 16px;
  transition: border-color .15s var(--ease);
}

.project-link { text-decoration: none; color: inherit; display: block; }
.project-link:hover .card { border-color: var(--line-2); }

/* Persona banner */
.persona-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
  padding: 16px;
  margin-bottom: 20px;
  border-radius: var(--radius);
  background: var(--surface);
  border: 1px solid var(--line);
}
.pb-left { display: flex; align-items: center; gap: 12px; flex: 1; min-width: 240px; }
.pb-avatar-wrap { position: relative; flex-shrink: 0; }
.pb-avatar {
  width: 56px; height: 56px;
  border-radius: 10px;
  object-fit: cover;
}
.avatar-dot {
  position: absolute;
  right: -2px; bottom: 2px;
  width: 10px; height: 10px;
  border-radius: 50%;
  background: var(--live);
  border: 2px solid var(--surface);
}
.role-chip {
  display: inline-block;
  font-size: 12px;
  font-weight: 500;
  letter-spacing: 0;
  color: var(--muted);
  background: transparent;
  border: 1px solid var(--line-2);
  border-radius: 4px;
  padding: 1px 6px;
  margin-bottom: 6px;
}
.pb-copy strong { display: block; font-size: 15px; font-weight: 500; }

/* Hero */
.hero-glass {
  position: relative;
  overflow: hidden;
  padding: 24px;
  border-radius: 12px;
  background: var(--surface);
  border: 1px solid var(--line);
  margin-bottom: 20px;
}
.hero-layout {
  display: grid;
  grid-template-columns: 1.4fr 0.9fr;
  gap: 24px;
  align-items: center;
}
.editorial-lead {
  font-size: clamp(1.3rem, 2.2vw, 1.75rem);
  font-weight: 500;
  line-height: 1.32;
  letter-spacing: -0.01em;
  margin: 0 0 12px;
  max-width: 30ch;
}
.inline-agent {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  vertical-align: middle;
  margin: 0 2px;
  border-radius: 6px;
  overflow: hidden;
}
.inline-agent img { width: 28px; height: 28px; object-fit: cover; display: block; }
.hero-portrait-card {
  position: relative;
  justify-self: end;
  width: 100%;
  max-width: 380px;
  border-radius: var(--radius);
  padding: 8px;
  background: var(--surface-2);
  border: 1px solid var(--line);
}
.hero-portrait-card img {
  width: 100%;
  aspect-ratio: 1 / 1;
  object-fit: cover;
  border-radius: 6px;
  display: block;
}
.hero-portrait-caption {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 4px 2px;
  font-size: 12px;
  color: var(--muted);
}
.hero-portrait-caption strong { font-weight: 500; color: var(--ink); }

/* Scroll-linked hero: başlık hafifçe yukarı kacar, kart oturur */
.hero-layout [data-scroll-title] { will-change: transform; }
.hero-portrait-card[data-scroll-card] { transform-origin: 50% 0%; will-change: transform; }
@media (prefers-reduced-motion: reduce) {
  .hero-layout [data-scroll-title],
  .hero-portrait-card[data-scroll-card] { transform: none !important; }
}

/* Ajan sahnesi */
.agents-stage {
  position: relative;
  overflow: hidden;
  border-radius: 12px;
  background: var(--surface);
  border: 1px solid var(--line);
  margin-bottom: 20px;
}
.agents-stage-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 20px 0;
  font-size: 13px;
  color: var(--muted);
}
.agents-roster {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
  padding: 12px 20px 20px;
}
.agent-figure {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  text-decoration: none;
  color: var(--ink);
  padding: 8px;
  border-radius: var(--radius-sm);
  border: 1px solid transparent;
  transition: border-color .15s var(--ease), background .15s var(--ease);
}
.agent-figure:hover {
  background: var(--surface-2);
  border-color: var(--line);
}
.agent-figure img {
  width: 100%;
  aspect-ratio: 1 / 1;
  border-radius: 6px;
  object-fit: cover;
  display: block;
}
.agent-meta { width: 100%; padding-top: 8px; }
.agent-meta strong { display: block; font-size: 13px; font-weight: 500; }
.agent-meta span { font-size: 12px; color: var(--muted); }
.agent-tooltip {
  position: absolute;
  left: 50%;
  bottom: 52px;
  transform: translateX(-50%) translateY(4px);
  opacity: 0;
  pointer-events: none;
  min-width: 160px;
  padding: 8px 12px;
  border-radius: var(--radius-sm);
  background: #0a0908;
  border: 1px solid var(--line-2);
  transition: opacity .15s var(--ease), transform .15s var(--ease);
  text-align: left;
}
.agent-figure:hover .agent-tooltip { opacity: 1; transform: translateX(-50%) translateY(0); }
.agent-tooltip small { display: block; font-size: 11px; color: var(--muted); font-family: var(--mono); }
.agent-tooltip b { display: block; font-size: 13px; color: var(--ink); margin-top: 2px; font-weight: 500; }
.agents-live-bar {
  background: var(--surface-2);
  border-top: 1px solid var(--line);
  color: var(--muted);
  font-weight: 400;
  font-size: 12px;
  text-align: center;
  padding: 10px 16px;
  font-family: var(--mono);
}

/* Metrikler */
.bento-frame { margin-bottom: 20px; }
.stats-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 8px;
}
.stat {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 12px;
  text-decoration: none;
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: var(--radius);
  padding: 16px;
  transition: border-color .15s var(--ease);
}
a.stat:hover { border-color: var(--line-2); }
.stat-top { display: flex; align-items: center; gap: 8px; }
.stat-ico {
  width: 20px; height: 20px;
  border-radius: 4px;
  display: inline-flex; align-items: center; justify-content: center;
  font-size: 11px; color: var(--muted);
}
.stat span {
  font-size: 12px;
  font-weight: 400;
  letter-spacing: 0;
  color: var(--muted);
}
.stat strong {
  display: block;
  font-size: 1.6rem;
  font-weight: 500;
  letter-spacing: -0.01em;
  font-variant-numeric: tabular-nums;
  color: var(--ink);
}
.stat-foot {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--line);
  font-size: 12px;
  color: var(--muted);
}
.stat-foot::before {
  content: "";
  width: 4px; height: 4px;
  border-radius: 50%;
  background: var(--muted);
  flex-shrink: 0;
}

/* Dashboard */
.dash-columns {
  display: grid;
  grid-template-columns: 1.05fr 0.95fr;
  gap: 20px;
  align-items: start;
}
.feed-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 0;
  border-bottom: 1px solid var(--line);
}
.feed-item:last-child { border-bottom: 0; padding-bottom: 0; }
.feed-item a { color: var(--ink); text-decoration: none; font-weight: 450; }
.feed-item a:hover { color: var(--accent); }

/* Butonlar */
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  background: var(--accent);
  color: var(--accent-ink);
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  padding: 9px 16px;
  font-size: 14px;
  font-weight: 500;
  text-decoration: none;
  cursor: pointer;
  transition: background .15s var(--ease);
}
.btn:hover { background: var(--accent-hover); }
.btn:active { transform: scale(.99); }
.btn-sm { padding: 7px 12px; font-size: 13px; }
.btn-ghost, .btn-glass {
  background: transparent;
  color: var(--ink);
  border: 1px solid var(--line-2);
}
.btn-ghost:hover, .btn-glass:hover { background: var(--surface-2); border-color: var(--line-2); }
.btn-danger { background: transparent; border: 1px solid rgba(220, 120, 110, 0.4); color: #e2a49e; }
.btn-danger:hover { background: rgba(220, 120, 110, 0.1); }
.btn.is-loading, .btn:disabled { opacity: .6; cursor: progress; pointer-events: none; }

label { display: block; font-weight: 500; font-size: 13px; margin: 16px 0 6px; color: var(--ink); }
input:not([type]), input[type=text], input[type=url], input[type=number], input[type=search], input[type=password], textarea, select {
  width: 100%;
  padding: 9px 11px;
  border: 1px solid var(--line-2);
  border-radius: var(--radius-sm);
  font: inherit;
  font-size: 14px;
  color: var(--ink);
  background: #0a0908;
  outline: none;
  transition: border-color .15s var(--ease), box-shadow .15s var(--ease);
}
input:focus, textarea:focus, select:focus {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px rgba(221, 122, 65, 0.25);
}
input::placeholder, textarea::placeholder { color: #6d675f; }
select option { background: var(--surface); color: var(--ink); }
input[type=checkbox] { width: auto; accent-color: var(--accent); }
input[type=file] { padding: 8px 0; font: inherit; width: 100%; color: var(--muted); }
textarea { min-height: 110px; resize: vertical; }

.row { display: flex; gap: 12px; align-items: center; margin-top: 16px; flex-wrap: wrap; }
.tag {
  background: transparent;
  color: #d8c3b4;
  border: 1px solid var(--line-2);
  border-radius: 4px;
  padding: 2px 7px;
  font-size: 12px;
  font-weight: 500;
  display: inline-block;
  font-variant-numeric: tabular-nums;
}
.tag.done, .tag.success, .tag.published { background: transparent; color: #a9c79a; border-color: rgba(134, 176, 111, 0.35); }
.tag.failed, .tag.danger { background: transparent; color: #dfa19a; border-color: rgba(220, 120, 110, 0.35); }
.tag.queued, .tag.processing, .tag.warning { background: transparent; color: #d3b98c; border-color: rgba(203, 168, 110, 0.35); }
.danger { color: #dfa19a !important; }
form.inline { display: inline; }

.table-wrap { overflow-x: auto; -webkit-overflow-scrolling: touch; max-width: 100%; }
.table-wrap table { min-width: 620px; }
table {
  width: 100%;
  border-collapse: collapse;
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: var(--radius);
  overflow: hidden;
}
th, td { text-align: left; padding: 12px 16px; border-bottom: 1px solid var(--line); font-size: 14px; }
th {
  background: transparent;
  font-size: 12px;
  font-weight: 500;
  text-transform: none;
  letter-spacing: 0;
  color: var(--muted);
}
tr:last-child td { border-bottom: 0; }
a.video-link { color: var(--accent); text-decoration: none; font-weight: 450; }
a.video-link:hover { text-decoration: underline; }

.msg {
  background: var(--surface);
  border: 1px solid var(--line-2);
  color: var(--ink);
  padding: 12px 16px;
  border-radius: var(--radius-sm);
  margin-bottom: 16px;
}
.err-box {
  background: rgba(220, 120, 110, 0.08);
  border: 1px solid rgba(220, 120, 110, 0.35);
  color: #e8b6b0;
  padding: 12px 16px;
  border-radius: var(--radius-sm);
  margin-bottom: 16px;
  white-space: pre-wrap;
}

/* Asistan */
.persona-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
  margin-bottom: 16px;
}
.persona-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  gap: 8px;
  padding: 12px 8px;
  border-radius: var(--radius-sm);
  cursor: pointer;
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line);
  transition: border-color .15s var(--ease);
  font: inherit;
}
.persona-card img { width: 48px; height: 48px; border-radius: 8px; object-fit: cover; }
.persona-card strong { font-size: 13px; display: block; font-weight: 500; }
.persona-card span { font-size: 12px; color: var(--muted); }
.persona-card:hover, .persona-card.active { border-color: var(--accent); }

.chat {
  display: flex;
  flex-direction: column;
  gap: 12px;
  max-height: 58vh;
  overflow-y: auto;
  padding: 20px;
}
.msg-row { display: flex; align-items: flex-end; gap: 10px; max-width: 86%; }
.msg-row.ai { align-self: flex-start; }
.msg-row.user { align-self: flex-end; flex-direction: row-reverse; }
.msg-avatar { width: 32px; height: 32px; border-radius: 8px; object-fit: cover; flex-shrink: 0; }
.bubble {
  padding: 10px 14px;
  border-radius: 10px;
  white-space: normal;
  line-height: 1.55;
  font-size: 14px;
}
.bubble-user {
  background: var(--surface-2);
  color: var(--ink);
  border: 1px solid var(--line-2);
}
.bubble-ai {
  background: var(--surface);
  border: 1px solid var(--line);
  color: var(--ink);
}
.msg-attachment { display: block; max-width: 260px; max-height: 320px; border-radius: 8px; margin-bottom: 8px; border: 1px solid var(--line-2); object-fit: cover; }
.bubble-ai .msg-attachment { border-color: var(--line); }
.attach-chip[hidden] { display: none; }
.attach-chip { font-size: 12px; color: var(--muted); border: 1px solid var(--line); border-radius: 4px; padding: 3px 8px; cursor: pointer; white-space: nowrap; max-width: 180px; overflow: hidden; text-overflow: ellipsis; display: inline-block; vertical-align: middle; }
.bubble-sender { font-size: 11px; font-weight: 500; color: var(--muted); margin-bottom: 4px; font-family: var(--mono); }
.chat-form { display: flex; gap: 8px; margin-top: 12px; align-items: center; }
.chat-form input { min-width: 0; }

.script-body { white-space: pre-wrap; font-family: inherit; margin: 0; color: var(--ink); }
.grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
.pill {
  display: inline-block;
  background: transparent;
  border: 1px solid var(--line-2);
  border-radius: 6px;
  padding: 5px 11px;
  font-size: 13px;
  font-weight: 450;
  cursor: pointer;
  color: var(--ink);
  transition: border-color .15s var(--ease), background .15s var(--ease);
}
.pill:hover { border-color: var(--accent); background: var(--accent-soft); }
.beat-row { display: flex; gap: 12px; padding: 10px 0; border-bottom: 1px solid var(--line); }
.beat-row:last-child { border-bottom: 0; }
.filter-bar { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; margin-bottom: 16px; }
.filter-bar input, .filter-bar select { width: auto; min-width: 120px; }

@media (max-width: 960px) {
  .app-frame { flex-direction: column; }
  .glass-sidebar {
    position: relative; height: auto; width: 100%;
    flex-direction: row; flex-wrap: nowrap; align-items: center;
    padding: 8px 12px; gap: 4px;
    border-right: 0; border-bottom: 1px solid var(--line);
    overflow-x: auto; scrollbar-width: none;
  }
  .glass-sidebar::-webkit-scrollbar { display: none; }
  .brand-lockup { flex: 0 0 auto; border-bottom: 0; padding: 4px 8px 4px 0; }
  .nav-group { flex-direction: row; flex-wrap: nowrap; gap: 4px; }
  .nav-link { height: 32px; white-space: nowrap; }
  .nav-label, .sidebar-agent-card { display: none; }
  .glass-topbar { padding: 10px 16px; }
  .top-search input { width: 160px; }
  .studio-main { padding: 16px 16px 40px; }
  .hero-layout, .dash-columns, .grid2 { grid-template-columns: 1fr; }
  .agents-roster, .persona-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}

@media (max-width: 640px) {
  .glass-topbar { flex-wrap: wrap; gap: 8px; }
  .top-search { display: none; }
  .live-pill { display: none; }
  .crumb-cur { max-width: 46vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .studio-main { padding: 12px 12px 40px; }
}

/* Komut paleti */
.cmdk-overlay { position: fixed; inset: 0; z-index: 200; background: rgba(6, 5, 4, 0.8); display: flex; align-items: flex-start; justify-content: center; padding-top: 14vh; }
.cmdk-overlay[hidden] { display: none; }
.cmdk-panel { width: min(560px, 92vw); background: var(--surface); border: 1px solid var(--line-2); border-radius: 12px; overflow: hidden; }
.cmdk-input { width: 100%; border: 0; border-bottom: 1px solid var(--line); background: transparent; padding: 16px 20px; font-size: 15px; color: var(--ink); outline: none; }
.cmdk-list { max-height: 46vh; overflow-y: auto; padding: 8px; }
.cmdk-item { display: block; padding: 10px 12px; border-radius: 6px; color: var(--ink); text-decoration: none; font-size: 14px; }
.cmdk-item.on, .cmdk-item:hover { background: var(--surface-2); }
.cmdk-empty { padding: 16px; color: var(--muted); font-size: 13px; }
.cmdk-hint { padding: 8px 16px; font-size: 11px; color: var(--muted); border-top: 1px solid var(--line); font-family: var(--mono); }
.topbar-cmdk { cursor: pointer; font-size: 12px; padding: 5px 9px; border: 1px solid var(--line-2); border-radius: 6px; color: var(--muted); background: transparent; font-family: var(--mono); }
.topbar-cmdk:hover { color: var(--ink); border-color: var(--line-2); }

/* Carousel */
.stack { display: flex; flex-direction: column; }
.stack .row { margin-top: 16px; }
.tpl-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 8px; margin-top: 16px; }
.tpl-card { display: flex; flex-direction: column; gap: 4px; text-align: left; padding: 12px 14px; border-radius: var(--radius-sm); border: 1px solid var(--line); background: var(--surface); color: inherit; cursor: pointer; transition: border-color .15s var(--ease); font: inherit; }
.tpl-card:hover { border-color: var(--line-2); }
.tpl-card.sel { border-color: var(--accent); }
.tpl-card strong { font-size: 14px; font-weight: 500; }
.tpl-card span { font-size: 12px; line-height: 1.4; color: var(--muted); }
.slide-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 12px; margin-top: 8px; }
.slide-frame { margin: 0; }
.slide-frame iframe { width: 100%; aspect-ratio: 4 / 5; border: 1px solid var(--line); border-radius: 8px; background: #fff; display: block; }
.slide-frame figcaption { font-size: 12px; color: var(--muted); text-align: center; margin-top: 6px; }
.png-row { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 12px; margin-top: 12px; }
.png-row img { width: 100%; border-radius: 8px; border: 1px solid var(--line); display: block; }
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

    #[test]
    fn esc_html_ozel_karakterleri_kacar() {
        assert_eq!(
            esc("<a href='x'>&\"</a>"),
            "&lt;a href=&#39;x&#39;&gt;&amp;&quot;&lt;/a&gt;"
        );
        assert_eq!(esc("düz metin"), "düz metin");
    }

    #[test]
    fn url_q_bosluk_ve_utf8_kodlar() {
        assert_eq!(url_q("kahve tarifi"), "kahve%20tarifi");
        assert_eq!(url_q("ş"), "%C5%9F");
        assert_eq!(url_q("a/b?c"), "a%2Fb%3Fc");
    }

    #[test]
    fn active_section_basliklari_esler() {
        assert_eq!(active_section("Lara Asistan"), "asistan");
        assert_eq!(active_section("Video #3"), "viral");
        assert_eq!(active_section("Senaryo Atölyesi"), "senaryo");
        assert_eq!(active_section("Bilinmeyen"), "projects");
    }
}
