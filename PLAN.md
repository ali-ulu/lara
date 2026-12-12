# Lara — Kişisel Viral Video Stüdyosu

> Gump'ın **işlevlerini** sunan, ama tamamen özgün tasarım ve kodla, tek kullanıcı (Ali) için yazılan Rust uygulaması.
> İsim: **Lara** · Arayüz: tamamen özgün · Kod: özgün · Görsel varlık (logo/illüstrasyon/metin): Gump'tan alınmaz.

## 1. Amaç

TikTok + Reels'te yükselen videoları bul → neden viral olduğunu analiz et → kendi ürününe/içeriğine uyarla → senaryo yaz → kurguyu üret → **kendi hesabından
paylaş**. Tek kullanıcı, kendi API anahtarların, kendi verin.

## 2. Yasal/dürüst sınırlar

- Gump'ın kodu, tasarımı, markası, metinleri kopyalanmaz. İşlev benzerliği serbesttir.
- Veri çekme: ScrapeGraphAI gibi ücretli servislerle ve/veya resmi API'lerle yapılır; platform ToS'u senin sorumluluğunda.
- Paylaşım: **TikTok Content Posting API** ve **Instagram Graph API** (Content Publishing) üzerinden, kendi hesaplarınla.
  - TikTok: geliştirici uygulaması + `video.publish` / `video.upload` scope'ları; public post için uygulama incelemesi (audit) gerekebilir; audit öncesi sadece "inbox/taslak" modunda paylaşır.
  - Instagram: Business/Creator hesap + bağlı Facebook sayfası + `instagram_content_publish` izni gerekir.
- Gump'a otomatik giriş / onun API'sini çağırmak / aboneliğini sömürmek yok.

## 3. Mimari

Tek Rust binary, tek kullanıcı:

```
lara/
├── crates/
│   └── lara/                 # tek crate, modüller:
│       ├── main.rs           # axum sunucu, router
│       ├── auth.rs           # tek kullanıcı: local parola/oturum (veya sadece localhost)
│       ├── db.rs             # SQLite (sqlx), ileride Postgres
│       ├── models.rs         # Project, Video, Analysis, Script, RenderJob, Account
│       ├── collect/          # trend toplama (ScrapeGraphAI istemcisi, normalize)
│       ├── search.rs         # embedding + anlamsal arama (SQLite + vektör ya da brute-force cosine)
│       ├── analyze.rs        # viral analizi: hook/format/niş çıkarma (LLM)
│       ├── script.rs         # Script Studio: senaryo üretimi (ürün + viral örnek → senaryo)
│       ├── assistant.rs      # "Lara asistan": tool-calling'li sohbet (Claude API)
│       ├── editor/           # kurgu: ffmpeg pipeline + şablonlar (altyazı, kesme, müzik, CTA)
│       ├── publish/          # TikTok + Instagram yayınlama istemcileri
│       ├── mcp.rs            # MCP sunucusu (Claude/ChatGPT/Cursor bağlanır)
│       └── web/              # askama template'leri + statik asset'ler (özgün tasarım)
└── assets/                   # logo, ikonlar (özgün)
```

- **Arayüz:** server-rendered HTML + HTMX (reactif, tek binary) + kendi CSS'in. React yok — hız ve sadelik.
- **LLM:** Anthropic API (senin anahtarın `ANTHROPIC_API_KEY`).
- **Video:** ffmpeg (altyazı: whisper.cpp veya Groq Whisper API).
- **Vektör arama:** başlangıçta brute-force cosine (binlerce kayıt için yeterli), büyürse sqlite-vec.
- **Görev kuyruğu:** tokio task + SQLite tabanlı job tablosu (kurgu/yayınlama işleri).
- **Deploy:** önce `localhost`, sonra istersen ucuz VPS + Caddy (HTTPS).

## 4. Veri modeli (taslak)

- `projects(id, name, product_desc, niche, brand_kit_json, created_at)`
- `videos(id, platform, url, external_id, author, views, likes, caption, hook, format, niche, transcript, analysis_json, fetched_at, embedding BLOB)`
- `scripts(id, project_id, source_video_id, title, body, status, created_at)`
- `renders(id, script_id, template, output_path, status, created_at)`
- `accounts(id, platform, handle, tokens_json, expires_at)`  ← TikTok/IG OAuth token'ları (şifreli)
- `posts(id, render_id, account_id, platform, external_post_id, status, posted_at)`
- `jobs(id, kind, payload_json, status, error, created_at)`
- `chats(id, ...)` + `messages(...)`

## 5. Modül planı (Gump karşılığı → Lara)

| Gump | Lara | Not |
|---|---|---|
| Gumpilote | **Lara Asistan** | Chat + tool-calling: `search_viral`, `analyze_video`, `write_script`, `render_video`, `publish_video`, `list_projects` |
| Super Search | **Derin Arama** | Anlamsal arama (embedding) + filtreler (niş, platform, tarih, izlenme) |
| Viral Kütüphane | **Viral Arşiv** | Toplanan videolar, hook/format/niş etiketleri, yeniden çekilecekler listesi |
| Script Studio | **Senaryo Atölyesi** | Ürün + viral örnek → çekime hazır senaryo (sahne, replik, altyazı metni) |
| Kurgu | **Kurgu Stüdyosu** | ffmpeg şablonları: dikey 9:16, altyazı, hız, müzik, intro/CTA; önizleme + export |
| AI Influencers | **Avatarlar** (Faz 6) | Harici avatar API'leri (HeyGen vb.) — en son |
| MCP | **Lara MCP** | `lara mcp` alt komutu; Claude Code/Desktop'a bağlanır |
| Projelerim | **Projelerim** | Ürün/marka bazlı çalışma alanları |
| Paylaşımlar | **Paylaşımlarım** | Yayınlanan postlar + performans (views/likes, API'den) |
| İçerik stratejim | **Strateji** | Haftalık içerik planı: hangi format, hangi gün, hangi hook |
| Kredi sistemi | **Yok** | Tek kullanıcı; sadece API maliyet takibi (opsiyonel sayaç) |

## 6. Yayınlama akışı (kendi hesabın)

1. **Bağla:** Ayarlar → TikTok / Instagram → OAuth ile yetkilendir (token'lar şifreli saklanır).
2. **Hazırla:** Kurgu çıktısı (mp4, 9:16, H.264) + başlık + açıklama + hashtag'ler + kapak karesi.
3. **Paylaş:**
   - TikTok: Content Posting API — `video.upload` (taslak/inbox) ya da `video.publish` (doğrudan). Audit tamamlanana dek taslak modu.
   - Instagram: Graph API — container oluştur → `media_publish`. Hesap Business/Creator + FB sayfasına bağlı olmalı.
4. **Takip:** `posts` tablosu + periyodik senkron (izlenme/beğeni) → Strateji ekranına beslenir.

## 7. Fazlar

- **Faz 0 — Plan** (bu dosya) ✅
- **Faz 1 — İskelet:** axum + SQLite + auth (tek kullanıcı) + proje CRUD + boş UI iskeleti (özgün tasarım)
- **Faz 2 — Veri toplama:** ScrapeGraphAI istemcisi + normalizer + Viral Arşiv listesi/detay
- **Faz 3 — Derin Arama:** embedding + arama UI'ı
- **Faz 4 — Senaryo Atölyesi + Lara Asistan** (tool-calling)
- **Faz 5 — Kurgu Stüdyosu:** ffmpeg şablonları, altyazı, export
- **Faz 6 — Yayınlama:** TikTok + Instagram OAuth + paylaşım + Paylaşımlarım
- **Faz 7 — MCP sunucusu** + strateji ekranı
- **Faz 8 — (opsiyonel) Avatarlar**

## 8. Gereken anahtarlar/hesaplar

- `ANTHROPIC_API_KEY` (senaryo + asistan + analiz)
- `SCRAPEGRAPH_API_KEY` (trend verisi)
- TikTok Developers app (Client Key/Secret) — audit gerekiyor
- Meta for Developers app + IG Business/Creator hesabı + FB sayfası
- (Opsiyonel) Groq/OpenAI Whisper anahtarı (altyazı), HeyGen (avatar)

## 9. Açık kararlar

1. Veritabanı: SQLite ile başla (önerim) / direkt Postgres?
2. Trend kaynağı kapsamı: sadece belirli nişler mi (örn. e-ticaret, gıda), yoksa genel mi?
3. Tasarım: koyu tema + aksan rengi? (öneri: koyu zemin + tek aksan, Gump değil kendi çizgin)
4. Deploy: sadece localhost mu, yoksa ileride VPS?
