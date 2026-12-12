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
