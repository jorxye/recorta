use std::{env, fs, path::PathBuf};

fn main() {
    // FFmpeg is embedded, compressed, inside the executable.
    println!("cargo:rerun-if-changed=assets/ffmpeg.exe");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("ffmpeg.zst");
    let raw = fs::read("assets/ffmpeg.exe").expect("assets/ffmpeg.exe is missing: run scripts/fetch-ffmpeg.ps1");
    if !out.exists() {
        fs::write(&out, zstd::encode_all(&raw[..], 19).unwrap()).unwrap();
    }
    println!("cargo:rustc-env=FFMPEG_LEN={}", raw.len());
    tauri_build::build()
}
