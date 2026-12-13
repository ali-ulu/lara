use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use tokio::process::Command;

pub struct RenderJob {
    pub id: i64,
    pub template: String,
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub output_name: String,
    pub hook: String,
    pub cta: String,
    pub captions: String,
    pub comment_author: String,
    pub comment_text: String,
    pub auto_transcribe: bool,
    pub remove_silence: bool,
}

fn absolutize(p: PathBuf) -> PathBuf {
    if p.is_absolute() {
        p
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join(p)
    }
}

/// Veri dizini: LARA_DATA_DIR > cwd/data (geriye uyum) > exe dizini/data.
/// Her durumda mutlak yol doner.
pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("LARA_DATA_DIR") {
        let t = d.trim();
        if !t.is_empty() {
            return absolutize(PathBuf::from(t));
        }
    }
    if let Ok(cwd) = std::env::current_dir()
        && (cwd.join("data").exists() || cwd.join("lara.db").exists())
    {
        return cwd.join("data");
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(p) = exe.parent()
    {
        return p.join("data");
    }
    absolutize(PathBuf::from("data"))
}

pub fn uploads_dir() -> PathBuf {
    data_dir().join("uploads")
}

pub fn renders_dir() -> PathBuf {
    data_dir().join("renders")
}

pub fn ensure_dirs() {
    let _ = std::fs::create_dir_all(uploads_dir());
    let _ = std::fs::create_dir_all(renders_dir());
}

/// Render'i arka planda baslatir; gerekirse once sessizlik keser ve Whisper ile altyazi cikarir.
pub fn spawn(pool: SqlitePool, mut job: RenderJob) {
    tokio::spawn(async move {
        let _ = sqlx::query("UPDATE renders SET status = 'processing' WHERE id = ?")
            .bind(job.id)
            .execute(&pool)
            .await;

        let mut warnings: Vec<String> = Vec::new();
        let mut tmp_jump: Option<PathBuf> = None;
        if job.remove_silence {
            match probe_duration(&job.input_path).await {
                Ok(dur) => {
                    let jc_dir = data_dir().join("tmp");
                    let _ = tokio::fs::create_dir_all(&jc_dir).await;
                    let jc_path = jc_dir.join(format!("jc_{}.mp4", job.id));
                    match cut_silences(&job.input_path, &jc_path, dur).await {
                        Ok(true) => {
                            job.input_path = jc_path.clone();
                            tmp_jump = Some(jc_path);
                        }
                        Ok(false) => warnings.push("Jump-cut uygulanamadi: sessizlik bulunamadi, ses yok ya da ffmpeg basarisiz (detaylar sunucuda loglandi)".to_string()),
                        Err(e) => {
                            eprintln!("Jump-cut hatasi (render {}): {e}", job.id);
                            warnings.push(format!("Jump-cut uygulanamadi: {e}"));
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Sure okunamadi (render {}): {e}", job.id);
                    warnings.push(format!("Jump-cut atlandi, sure okunamadi: {e}"));
                }
            }
        }

        if job.auto_transcribe && job.captions.trim().is_empty() {
            match crate::transcribe::transcribe_media_file(&pool, &job.input_path).await {
                Ok(txt) if !txt.trim().is_empty() => {
                    job.captions = txt.clone();
                    let _ = sqlx::query("UPDATE renders SET captions = ? WHERE id = ?")
                        .bind(&txt)
                        .bind(job.id)
                        .execute(&pool)
                        .await;
                }
                Ok(_) => warnings.push("Otomatik transkript bos dondu; altyazi eklenmedi".to_string()),
                Err(e) => {
                    eprintln!("Transkript hatasi (render {}): {e}", job.id);
                    warnings.push(format!("Otomatik transkript basarisiz: {e}"));
                }
            }
        }

        let res = run(&job).await;
        if let Some(p) = tmp_jump {
            let _ = tokio::fs::remove_file(p).await;
        }

        match res {
            Ok(()) => {
                // Jump-cut/transkript uyarisi varsa 'done' ama error alaninda uyari metni tasinir
                let warning = if warnings.is_empty() {
                    None
                } else {
                    Some(format!("Uyarı: {}", warnings.join(" | ")))
                };
                let _ = sqlx::query(
                    "UPDATE renders SET status = 'done', output_name = ?, error = ? WHERE id = ?",
                )
                .bind(&job.output_name)
                .bind(&warning)
                .bind(job.id)
                .execute(&pool)
                .await;
            }
            Err(e) => {
                let detail = if warnings.is_empty() {
                    e
                } else {
                    format!("{e} (uyari: {})", warnings.join(" | "))
                };
                let _ = sqlx::query("UPDATE renders SET status = 'failed', error = ? WHERE id = ?")
                    .bind(&detail)
                    .bind(job.id)
                    .execute(&pool)
                    .await;
            }
        }
    });
}

fn push_drawtext(
    filters: &mut Vec<String>,
    tmp: &Path,
    filename: &str,
    content: &str,
    font_arg: &str,
    style: &str,
) -> Result<(), String> {
    let f = tmp.join(filename);
    std::fs::write(&f, content).map_err(|e| e.to_string())?;
    filters.push(format!(
        "drawtext={}textfile='{}':{}",
        font_arg,
        escape_filter_path(&f),
        style
    ));
    Ok(())
}

async fn run(job: &RenderJob) -> Result<(), String> {
    let duration = probe_duration(&job.input_path).await?;
    if duration <= 0.5 {
        return Err("Video suresi okunamadi ya da cok kisa".into());
    }

    let tmp = data_dir().join("tmp").join(job.id.to_string());
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;

    let font = pick_font();
    let fa = font
        .as_deref()
        .map(|f| format!("fontfile='{}':", f))
        .unwrap_or_default();

    let mut filters = vec![
        "scale=1080:1920:force_original_aspect_ratio=increase".to_string(),
        "crop=1080:1920".to_string(),
        "setsar=1".to_string(),
    ];

    let tpl = job.template.as_str();
    let is_clean = tpl == "clean_9x16";

    // Yorum balonu: comment_reply sablonu veya yorum metni girildiyse ilk 4.5 saniyede ustte beyaz kart
    if !is_clean && !job.comment_text.trim().is_empty() {
        let author = if job.comment_author.trim().is_empty() {
            "izleyici".to_string()
        } else {
            job.comment_author.trim().trim_start_matches('@').to_string()
        };
        let wrapped = split_captions(job.comment_text.trim(), 30).join("\n");
        let bubble_txt = format!("@{author} yorumuna yanit:\n{wrapped}");
        let end = duration.min(4.5);
        push_drawtext(
            &mut filters,
            &tmp,
            "comment.txt",
            &bubble_txt,
            &fa,
            &format!("fontcolor=black:fontsize=42:box=1:boxcolor=white@0.92:boxborderw=26:x=(w-text_w)/2:y=h*0.12:enable='between(t,0,{end:.2})'"),
        )?;
    }

    // Sablon bazli ust basliklar
    match tpl {
        "bad_good_great" => {
            let third = duration / 3.0;
            let stages = [
                ("bgg1.txt", "1. KOTU", "red@0.75", 0.0, third),
                ("bgg2.txt", "2. IYI", "orange@0.80", third, third * 2.0),
                ("bgg3.txt", "3. EFSANE", "green@0.75", third * 2.0, duration),
            ];
            for (fnm, label, color, s, e) in stages {
                push_drawtext(
                    &mut filters,
                    &tmp,
                    fnm,
                    label,
                    &fa,
                    &format!("fontcolor=white:fontsize=76:box=1:boxcolor={color}:boxborderw=24:x=(w-text_w)/2:y=h*0.14:enable='between(t,{s:.2},{e:.2})'"),
                )?;
            }
        }
        "before_after" => {
            let half = duration / 2.0;
            push_drawtext(
                &mut filters,
                &tmp,
                "ba1.txt",
                "ONCESI",
                &fa,
                &format!("fontcolor=white:fontsize=78:box=1:boxcolor=black@0.65:boxborderw=24:x=(w-text_w)/2:y=h*0.14:enable='between(t,0,{half:.2})'"),
            )?;
            push_drawtext(
                &mut filters,
                &tmp,
                "ba2.txt",
                "SONRASI",
                &fa,
                &format!("fontcolor=yellow:fontsize=78:box=1:boxcolor=black@0.65:boxborderw=24:x=(w-text_w)/2:y=h*0.14:enable='between(t,{half:.2},{duration:.2})'"),
            )?;
        }
        "top5_list" => {
            let step = duration / 5.0;
            for idx in 0..5 {
                let rank = 5 - idx;
                let s = idx as f64 * step;
                let e = ((idx + 1) as f64 * step).min(duration);
                push_drawtext(
                    &mut filters,
                    &tmp,
                    &format!("top_{rank}.txt"),
                    &format!("TOP {rank}"),
                    &fa,
                    &format!("fontcolor=white:fontsize=80:box=1:boxcolor=blue@0.72:boxborderw=24:x=(w-text_w)/2:y=h*0.14:enable='between(t,{s:.2},{e:.2})'"),
                )?;
            }
        }
        "vs_compare" => {
            let header = if job.hook.trim().is_empty() {
                "KARSILASTIRMA"
            } else {
                job.hook.trim()
            };
            push_drawtext(
                &mut filters,
                &tmp,
                "vs.txt",
                header,
                &fa,
                "fontcolor=yellow:fontsize=68:box=1:boxcolor=black@0.65:boxborderw=24:x=(w-text_w)/2:y=h*0.14",
            )?;
        }
        "captions_only" | "clean_9x16" => {}
        _ => {
            // hook_cta / comment_reply: Hook ilk 3 saniye ust bolgede
            if !job.hook.trim().is_empty() && job.comment_text.trim().is_empty() {
                push_drawtext(
                    &mut filters,
                    &tmp,
                    "hook.txt",
                    job.hook.trim(),
                    &fa,
                    "fontcolor=white:fontsize=84:box=1:boxcolor=black@0.45:boxborderw=26:x=(w-text_w)/2:y=h*0.16:enable='between(t,0,3)'",
                )?;
            }
        }
    }

    // Altyazi: clean_9x16 haric tum sablonlarda cumlelere bolunmus zamanli altyazi
    if !is_clean {
        let caption_chunks = split_captions(&job.captions, 44);
        if !caption_chunks.is_empty() {
            let per = duration / caption_chunks.len() as f64;
            for (i, chunk) in caption_chunks.iter().enumerate() {
                let start = i as f64 * per;
                let end = ((i + 1) as f64 * per).min(duration);
                push_drawtext(
                    &mut filters,
                    &tmp,
                    &format!("cap_{i}.txt"),
                    chunk,
                    &fa,
                    &format!("fontcolor=white:fontsize=54:box=1:boxcolor=black@0.55:boxborderw=18:x=(w-text_w)/2:y=h*0.72:enable='between(t,{start:.2},{end:.2})'"),
                )?;
            }
        }
    }

    // CTA: clean_9x16 ve captions_only haric son 2.5 saniye
    if !is_clean && tpl != "captions_only" && !job.cta.trim().is_empty() {
        let start = (duration - 2.5).max(0.0);
        push_drawtext(
            &mut filters,
            &tmp,
            "cta.txt",
            job.cta.trim(),
            &fa,
            &format!("fontcolor=yellow:fontsize=72:box=1:boxcolor=black@0.5:boxborderw=22:x=(w-text_w)/2:y=h*0.38:enable='gte(t,{start:.2})'"),
        )?;
    }

    let has_audio = has_audio_stream(&job.input_path).await;
    let vf = filters.join(",");

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-i"])
        .arg(&job.input_path)
        .args([
            "-vf",
            &vf,
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "23",
            "-pix_fmt",
            "yuv420p",
        ]);

    if has_audio {
        cmd.args([
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11",
        ]);
    } else {
        cmd.arg("-an");
    }

    cmd.args(["-movflags", "+faststart"]).arg(&job.output_path);

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("ffmpeg calistirilamadi: {e}"))?;

    let _ = std::fs::remove_dir_all(&tmp);

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let tail: String = err
            .chars()
            .rev()
            .take(600)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!("ffmpeg hatasi: {tail}"));
    }
    Ok(())
}

pub(crate) async fn probe_duration(path: &Path) -> Result<f64, String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .await
        .map_err(|e| format!("ffprobe calistirilamadi: {e}"))?;
    if !out.status.success() {
        return Err("Video okunamadi (ffprobe)".into());
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .map_err(|_| "Sure ayristirilamadi".to_string())
}

async fn has_audio_stream(path: &Path) -> bool {
    let Ok(out) = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=index",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .await
    else {
        return false;
    };
    out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty()
}

pub(crate) fn parse_speech_intervals(stderr: &str, duration: f64, pad: f64) -> Vec<(f64, f64)> {
    let mut silences: Vec<(f64, f64)> = Vec::new();
    let mut cur_start: Option<f64> = None;

    for line in stderr.lines() {
        if let Some(pos) = line.find("silence_start:") {
            let token = line[pos + "silence_start:".len()..]
                .split_whitespace()
                .next()
                .unwrap_or("");
            if let Ok(v) = token.parse::<f64>() {
                cur_start = Some(v.clamp(0.0, duration));
            }
        } else if let Some(pos) = line.find("silence_end:") {
            let token = line[pos + "silence_end:".len()..]
                .split_whitespace()
                .next()
                .unwrap_or("");
            if let Ok(v) = token.parse::<f64>() {
                let s = cur_start.take().unwrap_or(0.0);
                let e = v.clamp(s, duration);
                silences.push((s, e));
            }
        }
    }
    if let Some(s) = cur_start {
        silences.push((s, duration));
    }

    let mut raw_speech: Vec<(f64, f64)> = Vec::new();
    let mut pos = 0.0;
    for (ss, se) in silences {
        if ss > pos + 0.05 {
            raw_speech.push((pos, ss));
        }
        if se > pos {
            pos = se;
        }
    }
    if duration > pos + 0.05 {
        raw_speech.push((pos, duration));
    }

    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (s, e) in raw_speech {
        let ps = (s - pad).max(0.0);
        let pe = (e + pad).min(duration);
        if pe - ps < 0.12 {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && ps <= last.1 + 0.05
        {
            last.1 = last.1.max(pe);
            continue;
        }
        merged.push((ps, pe));
    }
    merged
}

pub(crate) fn build_select_expression(keep: &[(f64, f64)]) -> String {
    keep.iter()
        .map(|(s, e)| format!("between(t,{s:.3},{e:.3})"))
        .collect::<Vec<_>>()
        .join("+")
}

async fn cut_silences(input: &Path, out: &Path, duration: f64) -> Result<bool, String> {
    if !has_audio_stream(input).await || duration <= 1.0 {
        return Ok(false);
    }
    let detect = Command::new("ffmpeg")
        .args(["-hide_banner", "-i"])
        .arg(input)
        .args(["-af", "silencedetect=noise=-32dB:d=0.40", "-f", "null", "-"])
        .output()
        .await
        .map_err(|e| format!("silencedetect calistirilamadi: {e}"))?;

    let stderr = String::from_utf8_lossy(&detect.stderr);
    let keep = parse_speech_intervals(&stderr, duration, 0.08);
    let kept_sum: f64 = keep.iter().map(|(s, e)| e - s).sum();
    if keep.is_empty() || kept_sum < 0.5 || (duration - kept_sum) < 0.30 {
        return Ok(false);
    }

    // select/aselect + yeniden numaralandirma: komut satiri segment sayisiyla
    // birlikte guvenle olceklenir (ffmpeg 9.1'de -filter_complex_script yok), hicbir kesit atilmaz.
    let expr = build_select_expression(&keep);
    let vf = format!("select='{expr}',setpts=N/FRAME_RATE/TB");
    let af = format!("aselect='{expr}',asetpts=N/SR/TB");

    let res = Command::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(input)
        .args(["-vf", &vf, "-af", &af])
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "23",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
        ])
        .arg(out)
        .output()
        .await
        .map_err(|e| format!("jump-cut ffmpeg hatasi: {e}"))?;

    if !res.status.success() {
        let err = String::from_utf8_lossy(&res.stderr);
        let tail: String = err.chars().rev().take(400).collect::<String>().chars().rev().collect();
        eprintln!("jump-cut ffmpeg basarisiz: {tail}");
        return Ok(false);
    }
    Ok(out.exists())
}

pub async fn slice_video_clip(input: &Path, start: f64, end: f64) -> Result<String, String> {
    if end <= start + 0.5 {
        return Err("Klip suresi en az 0.5 saniye olmali".into());
    }
    let fnm = format!("clip_{}.mp4", uuid::Uuid::new_v4());
    let dst = uploads_dir().join(&fnm);
    let has_audio = has_audio_stream(input).await;
    let ss = format!("{start:.2}");
    let to = format!("{end:.2}");

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-ss", &ss, "-to", &to, "-i"])
        .arg(input)
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-pix_fmt", "yuv420p"]);
    if has_audio {
        cmd.args(["-c:a", "aac", "-b:a", "128k"]);
    } else {
        cmd.arg("-an");
    }
    let out = cmd
        .arg(&dst)
        .output()
        .await
        .map_err(|e| format!("klip kesme hatasi: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Klip kesilemedi: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(fnm)
}

fn split_captions(text: &str, max_chars: usize) -> Vec<String> {
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    for sentence in text
        .split(['.', '!', '?', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if sentence.chars().count() > max_chars {
            if !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
            }
            let mut rest = sentence.to_string();
            while rest.chars().count() > max_chars {
                let cut: String = rest.chars().take(max_chars).collect();
                // rfind bayt konumu dondurur; take/skip karakter sayar (Turkce cok baytli harfler).
                let at = cut
                    .rfind(' ')
                    .map(|b| cut[..b].chars().count())
                    .filter(|&n| n > 0)
                    .unwrap_or(max_chars);
                let piece: String = rest.chars().take(at).collect();
                if !piece.trim().is_empty() {
                    chunks.push(piece.trim().to_string());
                }
                rest = rest.chars().skip(at).collect::<String>().trim().to_string();
            }
            if !rest.is_empty() {
                current = rest;
            }
            continue;
        }
        let candidate = if current.is_empty() {
            sentence.to_string()
        } else {
            format!("{current}. {sentence}")
        };
        if candidate.chars().count() > max_chars {
            chunks.push(std::mem::take(&mut current));
            current = sentence.to_string();
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn escape_filter_path(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "/")
        .replace(':', "\\:")
        .replace('\'', "\\'")
}

fn pick_font() -> Option<String> {
    let candidates = [
        "C:/Windows/Fonts/arialbd.ttf",
        "C:/Windows/Fonts/Arial_Bold.TTF",
        "C:/Windows/Fonts/segoeuib.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ];
    candidates
        .iter()
        .find(|p| Path::new(p).exists())
        .map(|p| p.replace(':', "\\:"))
}

#[cfg(test)]
mod tests {
    use super::{build_select_expression, escape_filter_path, split_captions};

    #[test]
    fn select_expression_contains_all_segments() {
        let segs: Vec<(f64, f64)> = (0..45).map(|i| (i as f64, i as f64 + 0.5)).collect();
        let expr = build_select_expression(&segs);
        assert_eq!(expr.matches("between(t,").count(), 45);
        assert!(expr.contains("between(t,44.000,44.500)"));
        assert!(expr.starts_with("between(t,0.000,0.500)"));
    }

    #[test]
    fn select_expression_single_segment() {
        let expr = build_select_expression(&[(1.5, 4.25)]);
        assert_eq!(expr, "between(t,1.500,4.250)");
    }

    #[test]
    fn split_captions_kisa_metni_tek_parca_birakir() {
        assert_eq!(split_captions("Kisa bir cumle.", 44), vec!["Kisa bir cumle"]);
        assert!(split_captions("   ", 44).is_empty());
    }

    #[test]
    fn split_captions_cumleleri_sinirda_boler() {
        assert_eq!(split_captions("Bir. Iki. Uc.", 5), vec!["Bir", "Iki", "Uc"]);
    }

    #[test]
    fn split_captions_uzun_turkce_cumlede_karakter_kaybetmez() {
        let text = "Bu cümlede şğüöçı karakterleri var ve tek bir uzun cümle olduğu için parçalara bölünmesi gerekiyor";
        let chunks = split_captions(text, 30);
        assert!(chunks.len() > 1, "{chunks:?}");
        let joined = chunks.join(" ");
        for word in text.split_whitespace() {
            assert!(joined.contains(word), "kaybolan kelime: {word}");
        }
        assert!(chunks.iter().all(|c| c.chars().count() <= 30), "{chunks:?}");
    }

    #[test]
    fn escape_filter_path_ffmpeg_ozel_karakterleri_kacar() {
        assert_eq!(
            escape_filter_path(std::path::Path::new("/tmp/a b/c:d'e.txt")),
            "/tmp/a b/c\\:d\\'e.txt"
        );
        assert_eq!(
            escape_filter_path(std::path::Path::new(r"C:\tmp\x.txt")),
            "C\\:/tmp/x.txt"
        );
    }
}
