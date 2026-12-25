#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod video;

use std::{
    fs,
    io::{BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Mutex, OnceLock},
};
use tauri::{Emitter, Manager, State, WebviewWindow};

const NO_WINDOW: u32 = 0x0800_0000;
const FFMPEG_ZST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ffmpeg.zst"));

#[derive(Default)]
struct Running(Mutex<Option<Child>>);

/// Unpacks the bundled FFmpeg the first time it is needed.
fn ffmpeg() -> Result<PathBuf, String> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let _guard = LOCK.get_or_init(Default::default).lock().map_err(|e| e.to_string())?;
    let len: u64 = env!("FFMPEG_LEN").parse().unwrap_or(0);
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Recorta");
    let exe = dir.join(format!("ffmpeg-{len}.exe"));
    let ready = || fs::metadata(&exe).map(|m| m.len() == len).unwrap_or(false);
    if ready() {
        return Ok(exe);
    }
    let unpack = || -> std::io::Result<()> {
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("ffmpeg-{}.tmp", std::process::id()));
        zstd::stream::copy_decode(FFMPEG_ZST, fs::File::create(&tmp)?)?;
        fs::rename(&tmp, &exe)
    };
    match unpack() {
        // Another instance may have finished first.
        Err(e) if !ready() => Err(format!("engine: {e}")),
        _ => {
            remove_old_engines(&dir, &exe);
            Ok(exe)
        }
    }
}

fn remove_old_engines(dir: &Path, keep: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path() != keep && entry.file_name().to_string_lossy().starts_with("ffmpeg-") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn command() -> Result<Command, String> {
    let mut cmd = Command::new(ffmpeg()?);
    cmd.creation_flags(NO_WINDOW).stdin(Stdio::null());
    Ok(cmd)
}

fn read_info(path: &str) -> Result<video::Info, String> {
    let out = command()?.args(["-hide_banner", "-i", path]).output().map_err(|e| e.to_string())?;
    video::parse_info(&String::from_utf8_lossy(&out.stderr)).ok_or_else(|| "unreadable".into())
}

/// First H.264 GPU encoder that really works on this machine.
fn gpu_encoder() -> Option<&'static str> {
    static FOUND: OnceLock<Option<&str>> = OnceLock::new();
    *FOUND.get_or_init(|| {
        ["h264_nvenc", "h264_qsv", "h264_amf"].into_iter().find(|name| {
            command().ok().is_some_and(|mut c| {
                c.args(["-v", "quiet", "-f", "lavfi", "-i", "color=s=640x360:d=0.2", "-pix_fmt", "yuv420p"])
                    .args(["-c:v", name, "-f", "null", "-"])
                    .status()
                    .is_ok_and(|s| s.success())
            })
        })
    })
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Runs FFmpeg reporting progress. Ok(false) means the user cancelled.
fn run(window: &WebviewWindow, args: &[String], length: f64) -> Result<bool, String> {
    let mut child = command()?
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("ffmpeg: no output")?;
    let mut stderr = child.stderr.take().ok_or("ffmpeg: no output")?;
    let errors = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).into_owned()
    });
    let running: State<Running> = window.state();
    *running.0.lock().map_err(|e| e.to_string())? = Some(child);

    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.parse::<f64>().ok()) {
            let _ = window.emit("progress", (us / 1e6 / length.max(0.05)).clamp(0.0, 1.0));
        }
    }

    // If `cancel` already took the process, there is nothing left to wait for.
    let child = running.0.lock().map_err(|e| e.to_string())?.take();
    let Some(mut child) = child else { return Ok(false) };
    if child.wait().map_err(|e| e.to_string())?.success() {
        return Ok(true);
    }
    let log = errors.join().unwrap_or_default();
    let mut tail: Vec<&str> = log.lines().rev().take(3).collect();
    tail.reverse();
    Err(format!("ffmpeg: {}", tail.join(" · ")))
}

#[tauri::command]
async fn pick(window: WebviewWindow, video_label: String, all_label: String) -> Option<String> {
    rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .add_filter(video_label, &["mp4", "mkv", "mov", "webm", "avi", "m4v", "wmv", "flv", "ts", "mts", "m2ts", "mpg", "mpeg", "3gp"])
        .add_filter(all_label, &["*"])
        .pick_file()
        .await
        .map(|f| f.path().to_string_lossy().into_owned())
}

#[tauri::command]
async fn open(window: WebviewWindow, path: String) -> Result<video::Info, String> {
    let p = path.clone();
    let info = blocking(move || read_info(&p)).await?;
    window.asset_protocol_scope().allow_file(&path).map_err(|e| e.to_string())?;
    Ok(info)
}

#[tauri::command]
async fn gpu() -> Option<&'static str> {
    blocking(|| Ok(gpu_encoder())).await.ok().flatten()
}

fn preview_file() -> PathBuf {
    std::env::temp_dir().join(format!("recorta-preview-{}.mp4", std::process::id()))
}

/// Light copy used only to watch formats WebView2 cannot play. None if cancelled.
#[tauri::command]
async fn preview(window: WebviewWindow, path: String, length: f64) -> Result<Option<String>, String> {
    let out = preview_file();
    let mut args: Vec<String> = ["-v", "error", "-y", "-progress", "pipe:1", "-nostats", "-i"].map(String::from).to_vec();
    args.push(path);
    args.extend(
        ["-map", "0:V:0", "-map", "0:a:0?", "-vf", "scale=-2:'min(720,ih)'", "-c:v", "libx264", "-preset", "ultrafast"]
            .map(String::from),
    );
    args.extend(["-crf", "26", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ac", "2"].map(String::from));
    args.push(out.to_string_lossy().into_owned());
    let w = window.clone();
    if !blocking(move || run(&w, &args, length)).await? {
        return Ok(None);
    }
    window.asset_protocol_scope().allow_file(&out).map_err(|e| e.to_string())?;
    Ok(Some(out.to_string_lossy().into_owned()))
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// None if cancelled.
#[tauri::command]
async fn export(window: WebviewWindow, path: String, job: video::Job, suffix: String) -> Result<Option<String>, String> {
    let source = PathBuf::from(&path);
    let ext = video::output_ext(&source.extension().unwrap_or_default().to_string_lossy(), &job);
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let mut dialog = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_file_name(format!("{stem}-{suffix}.{ext}"))
        .add_filter("Video", &[&ext]);
    if let Some(dir) = source.parent() {
        dialog = dialog.set_directory(dir);
    }
    let Some(file) = dialog.save_file().await else { return Ok(None) };
    let mut target = file.path().to_path_buf();
    if !target.extension().is_some_and(|e| e.eq_ignore_ascii_case(&ext)) {
        target.as_mut_os_string().push(format!(".{ext}"));
    }
    if same_file(&source, &target) {
        return Err("same_file".into());
    }
    blocking(move || run_export(&window, &path, &target, &ext, &job)).await
}

fn run_export(window: &WebviewWindow, path: &str, target: &Path, ext: &str, job: &video::Job) -> Result<Option<String>, String> {
    let info = read_info(path)?;
    let partial = target.with_extension(format!("part.{ext}"));
    let output = partial.to_string_lossy();
    let length = job.end - job.start;
    let gpu = if job.turbo && !job.lossless() { gpu_encoder() } else { None };
    let mut result = run(window, &video::build_args(path, &output, &info, job, gpu), length);
    if result.is_err() && gpu.is_some() {
        // Some sizes are rejected by GPU encoders: fall back to the CPU.
        result = run(window, &video::build_args(path, &output, &info, job, None), length);
    }
    if !matches!(result, Ok(true)) {
        let _ = fs::remove_file(&partial);
        return result.map(|_| None);
    }
    fs::rename(&partial, target).map_err(|e| format!("save: {e}"))?;
    Ok(Some(target.to_string_lossy().into_owned()))
}

#[tauri::command]
fn cancel(running: State<Running>) {
    if let Some(mut child) = running.0.lock().ok().and_then(|mut c| c.take()) {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[tauri::command]
fn reveal(path: String) {
    let _ = Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn();
}

/// Path received when a video is opened "with" Recorta or dropped on the .exe.
#[tauri::command]
fn initial_file() -> Option<String> {
    std::env::args().nth(1).filter(|p| Path::new(p).is_file())
}

fn main() {
    // Unpack the engine in the background so the first video opens without waiting.
    std::thread::spawn(|| {
        let _ = ffmpeg();
    });
    tauri::Builder::default()
        .manage(Running::default())
        .invoke_handler(tauri::generate_handler![pick, open, gpu, preview, export, cancel, reveal, initial_file])
        .build(tauri::generate_context!())
        .expect("could not start Recorta")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                cancel(app.state());
                let _ = fs::remove_file(preview_file());
            }
        });
}
