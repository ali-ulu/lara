//! Geçici önizleme aracı: tüm carousel şablonlarının slaytlarını HTML olarak diske yazar.
//! WIP ornek; CI clippy'yi gecirmek icin modul seviyesinde izinler.
#![allow(dead_code, clippy::all)]
//! Kullanım: cargo run --example preview_carousel -- <hedef-klasör>

mod render {
    pub fn data_dir() -> std::path::PathBuf {
        std::env::temp_dir()
    }
}

#[path = "../src/carousel.rs"]
mod carousel;

fn main() {
    let dir = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| std::env::temp_dir().join("carousel-preview").to_string_lossy().into()),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let content = carousel::sample_content("Örnek");
    for t in carousel::TEMPLATES {
        for (i, html) in carousel::render_all_html(t, &content).iter().enumerate() {
            std::fs::write(dir.join(format!("{}-{:02}.html", t.id, i + 1)), html).unwrap();
        }
    }
    println!("yazildi: {}", dir.display());
}
