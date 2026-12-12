//! Yerel anlamsal arama: hashed bag-of-ngrams + kosinus benzerligi.
//! Dis servis/anahtar gerektirmez. Ileride OpenAI embeddings ile degistirilebilir.

const DIM: usize = 512;

pub fn embed(text: &str) -> Vec<f32> {
    let mut v = vec![0f32; DIM];
    let tokens = tokenize(text);
    if tokens.is_empty() {
        return v;
    }
    for tok in &tokens {
        add_feature(&mut v, tok, 1.0);
    }
    // bigram'lar: kisa baglami yakalar
    for w in tokens.windows(2) {
        add_feature(&mut v, &format!("{} {}", w[0], w[1]), 0.7);
    }
    normalize(&mut v);
    v
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

pub fn to_bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

pub fn from_bytes(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.chars().count() > 1)
        .map(|s| s.to_string())
        .collect()
}

fn add_feature(v: &mut [f32], token: &str, weight: f32) {
    let h = fnv1a(token.as_bytes());
    let idx = (h % DIM as u64) as usize;
    let sign = if (h >> 63) & 1 == 1 { -1.0 } else { 1.0 };
    v[idx] += weight * sign;
}

fn fnv1a(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn normalize(v: &mut [f32]) {
    let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-8 {
        for x in v.iter_mut() {
            *x /= norm;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenize_kucuk_harfe_cevirir_ve_tek_karakterleri_atar() {
        assert_eq!(tokenize("V60 Kahve, TARIF!"), vec!["v60", "kahve", "tarif"]);
        assert!(tokenize("a b c !!!").is_empty());
        assert!(tokenize("").is_empty());
    }

    #[test]
    fn embed_bos_metinde_sifir_vektor_doner() {
        let v = embed("   ...   ");
        assert_eq!(v.len(), DIM);
        assert!(v.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn embed_birim_uzunluga_normalize_eder() {
        let v = embed("filtre kahve tarifi");
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5, "norm {norm}");
    }

    #[test]
    fn embed_noktalama_ve_buyuk_harfe_duyarsizdir() {
        assert_eq!(embed("Kahve, Tarif!"), embed("kahve tarif"));
    }

    #[test]
    fn embed_ayni_metin_icin_ayni_vektoru_uretir() {
        let a = embed("kurgu studyosu");
        let b = embed("kurgu studyosu");
        assert_eq!(a, b);
        assert!((cosine(&a, &b) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn cosine_uyumsuz_veya_bos_girdide_sifir_doner() {
        assert_eq!(cosine(&[], &[]), 0.0);
        assert_eq!(cosine(&[1.0, 0.0], &[1.0]), 0.0);
        assert_eq!(cosine(&[0.0, 0.0], &[0.0, 0.0]), 0.0);
    }

    #[test]
    fn bytes_gidis_donus_vektoru_korur() {
        let v = embed("viral hook senaryo");
        let bytes = to_bytes(&v);
        assert_eq!(bytes.len(), v.len() * 4);
        assert_eq!(from_bytes(&bytes), v);
    }

    #[test]
    fn from_bytes_eksik_son_parcayi_yok_sayar() {
        let bytes = to_bytes(&[1.0, 2.0, 3.0]);
        assert_eq!(from_bytes(&bytes[..11]), vec![1.0, 2.0]);
        assert!(from_bytes(&[]).is_empty());
    }

    #[test]
    fn fnv1a_bilinen_degerleri_uretir() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
    }
}
