//! Pure logic: read FFmpeg's media info and build its arguments.

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Info {
    pub duration: f64,
    /// Size as displayed (rotation already applied).
    pub width: u32,
    pub height: u32,
    pub ten_bit: bool,
    pub audio: Vec<String>,
}

/// Rectangle as fractions (0..1) of the visible frame.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Job {
    pub start: f64,
    pub end: f64,
    pub crop: Option<Rect>,
    /// true: the selected area is scaled back to the original size.
    pub zoom: bool,
    pub exact: bool,
    /// Encode on the GPU when one is available.
    #[serde(default)]
    pub turbo: bool,
}

impl Job {
    /// Time trim only, without exact cut: streams can be copied untouched.
    pub fn lossless(&self) -> bool {
        !self.exact && self.crop.is_none()
    }
}

pub fn parse_info(text: &str) -> Option<Info> {
    let mut duration = None;
    let mut size = None;
    let mut ten_bit = false;
    let mut audio = Vec::new();
    let mut quarter_turn = false;
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Duration: ") {
            let mut secs = 0.0;
            for part in rest.split(',').next()?.split(':') {
                secs = secs * 60.0 + part.trim().parse::<f64>().ok()?;
            }
            duration = Some(secs);
        } else if line.starts_with("Stream #") {
            if let Some((_, codec)) = line.split_once("Audio: ") {
                audio.push(codec.split([' ', ',']).next().unwrap_or("").to_string());
            } else if size.is_none() && line.contains("Video: ") && !line.contains("(attached pic)") {
                size = line.split([' ', ',']).find_map(|t| {
                    let (w, h) = t.split_once('x')?;
                    let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
                    (w >= 16 && h >= 16).then_some((w, h))
                });
                ten_bit = line.contains("p10le") || line.contains("p10be") || line.contains("p010");
            }
        } else if let Some((_, rest)) = line.split_once("rotation of ") {
            let deg: f64 = rest.split(' ').next()?.parse().ok()?;
            quarter_turn = (deg.abs() - 90.0).abs() < 1.0 || (deg.abs() - 270.0).abs() < 1.0;
        }
    }
    let (mut width, mut height) = size?;
    if quarter_turn {
        std::mem::swap(&mut width, &mut height);
    }
    Some(Info { duration: duration?, width, height, ten_bit, audio })
}

pub fn output_ext(input_ext: &str, job: &Job) -> String {
    let ext = input_ext.to_ascii_lowercase();
    if job.lossless() && !ext.is_empty() {
        ext
    } else if ext == "mkv" || ext == "mov" {
        ext
    } else {
        "mp4".into()
    }
}

/// Crop in even pixels (required by H.264 4:2:0), always inside the frame.
fn pixels(rect: Rect, width: u32, height: u32) -> (u32, u32, u32, u32) {
    let axis = |pos: f64, len: f64, total: u32| {
        let total = total & !1;
        let len = (((len * total as f64).round() as u32) & !1).clamp(16.min(total), total);
        let pos = (((pos * total as f64).round().max(0.0) as u32) & !1).min(total - len);
        (pos, len)
    };
    let (x, w) = axis(rect.x, rect.w, width);
    let (y, h) = axis(rect.y, rect.h, height);
    (x, y, w, h)
}

pub fn build_args(input: &str, output: &str, info: &Info, job: &Job, gpu: Option<&str>) -> Vec<String> {
    let start = job.start.max(0.0);
    let length = (job.end - start).max(0.05);
    let mut args: Vec<String> = Vec::new();
    let mut push = |items: &[&str]| args.extend(items.iter().map(|s| s.to_string()));

    push(&["-hide_banner", "-nostdin", "-y", "-v", "error", "-progress", "pipe:1", "-nostats"]);
    push(&["-ss", &format!("{start:.3}"), "-i", input, "-t", &format!("{length:.3}")]);
    push(&["-map", "0:V:0", "-map", "0:a?", "-map_metadata", "0"]);

    if job.lossless() {
        push(&["-map", "0:s?", "-c", "copy", "-avoid_negative_ts", "make_zero"]);
    } else {
        if let Some(rect) = job.crop {
            let (x, y, w, h) = pixels(rect, info.width, info.height);
            let mut filter = format!("crop={w}:{h}:{x}:{y}");
            if job.zoom {
                let (fw, fh) = (info.width & !1, info.height & !1);
                filter += &format!(",scale={fw}:{fh}:flags=lanczos");
            }
            push(&["-vf", &filter]);
        }
        let pix = if info.ten_bit { "yuv420p10le" } else { "yuv420p" };
        // GPU H.264 encoders cannot take 10-bit input, so those stay on the CPU.
        match gpu.filter(|_| job.turbo && !info.ten_bit) {
            Some("h264_nvenc") => push(&["-c:v", "h264_nvenc", "-preset", "p5", "-tune", "hq", "-rc", "vbr", "-cq", "19", "-b:v", "0"]),
            Some("h264_qsv") => push(&["-c:v", "h264_qsv", "-preset", "slow", "-global_quality", "19"]),
            Some("h264_amf") => push(&["-c:v", "h264_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", "18", "-qp_p", "20"]),
            _ => push(&["-c:v", "libx264", "-preset", "medium", "-crf", "17"]),
        }
        push(&["-pix_fmt", pix]);
        let mp4_safe = ["aac", "mp3", "ac3", "eac3", "alac", "flac", "opus"];
        if info.audio.iter().all(|c| mp4_safe.contains(&c.as_str())) {
            push(&["-c:a", "copy"]);
        } else {
            push(&["-c:a", "aac", "-b:a", "256k"]);
        }
    }
    if output.ends_with(".mp4") || output.ends_with(".mov") {
        push(&["-movflags", "+faststart"]);
    }
    push(&[output]);
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Input #0, mov,mp4,m4a, from 'a.mp4':
  Duration: 00:01:02.50, start: 0.000000, bitrate: 900 kb/s
  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, progressive), 1280x720 [SAR 1:1 DAR 16:9], 30 fps (default)
  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 48000 Hz, stereo, fltp, 128 kb/s (default)
At least one output file must be specified";

    fn info() -> Info {
        parse_info(SAMPLE).unwrap()
    }
    fn job() -> Job {
        Job { start: 2.0, end: 5.0, crop: None, zoom: false, exact: false, turbo: false }
    }
    fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
        &args[args.iter().position(|a| a == flag).unwrap() + 1]
    }

    #[test]
    fn reads_duration_size_and_audio() {
        let i = info();
        assert_eq!((i.duration, i.width, i.height, i.ten_bit), (62.5, 1280, 720, false));
        assert_eq!(i.audio, vec!["aac"]);
    }

    #[test]
    fn swaps_size_for_rotated_phone_video() {
        let text = SAMPLE.replace("At least", "      displaymatrix: rotation of -90.00 degrees\nAt least");
        let i = parse_info(&text).unwrap();
        assert_eq!((i.width, i.height), (720, 1280));
    }

    #[test]
    fn ignores_cover_art_and_audio_only_files() {
        let text = "  Duration: 00:00:10.00, x\n  Stream #0:0: Audio: mp3, 44100 Hz\n  Stream #0:1: Video: png, rgb24, 500x500 (attached pic)";
        assert_eq!(parse_info(text), None);
    }

    #[test]
    fn trim_only_copies_streams() {
        let a = build_args("in.mp4", "out.mp4", &info(), &job(), None);
        assert_eq!(after(&a, "-c"), "copy");
        assert_eq!(after(&a, "-ss"), "2.000");
        assert_eq!(after(&a, "-t"), "3.000");
        assert!(!a.contains(&"-vf".to_string()));
        assert_eq!(a.last().unwrap(), "out.mp4");
    }

    #[test]
    fn exact_cut_reencodes_in_high_quality() {
        let a = build_args("in.mp4", "out.mp4", &info(), &Job { exact: true, ..job() }, None);
        assert_eq!(after(&a, "-c:v"), "libx264");
        assert_eq!(after(&a, "-crf"), "17");
        assert_eq!(after(&a, "-pix_fmt"), "yuv420p");
    }

    #[test]
    fn crop_uses_even_pixels_inside_the_frame() {
        let crop = Some(Rect { x: 0.25, y: 0.5, w: 0.5011, h: 0.9 });
        let a = build_args("in.mp4", "out.mp4", &info(), &Job { crop, ..job() }, None);
        assert_eq!(after(&a, "-vf"), "crop=640:648:320:72");
    }

    #[test]
    fn zoom_scales_back_to_original_size() {
        let crop = Some(Rect { x: 0.0, y: 0.0, w: 0.5, h: 0.5 });
        let a = build_args("in.mp4", "out.mp4", &info(), &Job { crop, zoom: true, ..job() }, None);
        assert_eq!(after(&a, "-vf"), "crop=640:360:0:0,scale=1280:720:flags=lanczos");
    }

    #[test]
    fn turbo_uses_the_gpu_encoder_only_when_it_can() {
        let turbo = Job { exact: true, turbo: true, ..job() };
        let args = |i: &Info, j: &Job| build_args("in.mp4", "out.mp4", i, j, Some("h264_nvenc"));
        assert_eq!(after(&args(&info(), &turbo), "-c:v"), "h264_nvenc");
        assert_eq!(after(&args(&info(), &Job { turbo: false, ..turbo.clone() }), "-c:v"), "libx264");
        assert_eq!(after(&args(&Info { ten_bit: true, ..info() }, &turbo), "-c:v"), "libx264");
        assert_eq!(after(&args(&info(), &Job { turbo: true, ..job() }), "-c"), "copy");
    }

    #[test]
    fn keeps_container_when_copying_and_picks_a_compatible_one_otherwise() {
        assert_eq!(output_ext("webm", &job()), "webm");
        assert_eq!(output_ext("webm", &Job { exact: true, ..job() }), "mp4");
        assert_eq!(output_ext("MKV", &Job { exact: true, ..job() }), "mkv");
    }

    #[test]
    fn converts_audio_that_mp4_cannot_hold() {
        let mut i = info();
        i.audio = vec!["pcm_s16le".into()];
        let a = build_args("in.avi", "out.mp4", &i, &Job { exact: true, ..job() }, None);
        assert_eq!(after(&a, "-c:a"), "aac");
    }

    /// cargo test -- --ignored : uses the real FFmpeg in assets/.
    #[test]
    #[ignore]
    fn real_ffmpeg_exports_what_was_asked() {
        use std::process::Command;
        let ff = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/ffmpeg.exe");
        let dir = std::env::temp_dir().join("recorta test ñ");
        std::fs::create_dir_all(&dir).unwrap();
        let file = |n: &str| dir.join(n).to_string_lossy().into_owned();
        let run = |a: &[String]| {
            let o = Command::new(ff).args(a).output().unwrap();
            (o.status.success(), String::from_utf8_lossy(&o.stderr).into_owned())
        };
        let probe = |p: &str| parse_info(&run(&["-hide_banner".into(), "-i".into(), p.into()]).1).unwrap();
        let source = file("fuente.mp4");
        let make = "-v error -y -f lavfi -i testsrc2=size=1280x720:rate=30 -f lavfi -i sine=frequency=440 -t 10 -c:v libx264 -g 30 -pix_fmt yuv420p -c:a aac";
        let mut a: Vec<String> = make.split(' ').map(Into::into).collect();
        a.push(source.clone());
        assert!(run(&a).0);

        let i = probe(&source);
        let half = Some(Rect { x: 0.25, y: 0.25, w: 0.5, h: 0.5 });
        let cases = [
            ("copia.mp4", job(), (1280, 720)),
            ("exacto.mp4", Job { start: 2.5, end: 5.5, exact: true, ..job() }, (1280, 720)),
            ("recorte.mp4", Job { crop: half, ..job() }, (640, 360)),
            ("zoom.mp4", Job { crop: half, zoom: true, ..job() }, (1280, 720)),
        ];
        for (name, j, size) in cases {
            let out = file(name);
            let (ok, log) = run(&build_args(&source, &out, &i, &j, None));
            assert!(ok, "{name}: {log}");
            let r = probe(&out);
            assert_eq!((r.width, r.height), size, "{name}");
            assert!((r.duration - 3.0).abs() < 0.15, "{name}: dura {}", r.duration);
            assert_eq!(r.audio, vec!["aac"], "{name}");
        }
    }
}
