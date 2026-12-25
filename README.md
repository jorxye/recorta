# Recorta

**English** · [Español](README.es.md)

A tiny, portable video trimmer for Windows with a liquid glass interface. Trim, crop, zoom, export. Nothing else.

### [⬇ Download Recorta.exe](https://github.com/jorxye/recorta/releases/latest/download/Recorta.exe)

One file, about 36 MB, FFmpeg included. No installer, works offline, never touches your original.

![Recorta zooming into a video](docs/screenshot-en.png)

## Features

- **Trim** with draggable handles over timeline thumbnails, or type exact times
- **Crop** the frame: free, 16:9, 9:16 or 1:1
- **Zoom** into an area, scaled back to the original resolution
- **Live preview** of the result before exporting
- **Lossless** when you only trim; high quality re-encode otherwise
- **GPU turbo** export on NVIDIA, Intel or AMD when available
- Plays almost anything: formats the viewer can't show get a temporary preview
- English and Spanish

## Use

1. Drop a video on the window.
2. Move the two handles.
3. Optionally pick **Crop** or **Zoom** and drag the box (mouse wheel resizes it).
4. **Export**.

| Key | Action |
| --- | --- |
| `Space` | Play / pause |
| `I` / `O` | Set start / end |
| `←` `→` | Step one frame (`Shift`: one second) |

## About quality

| What you do | What happens |
| --- | --- |
| Trim only | Streams are copied: no quality loss. The start snaps to the previous keyframe. |
| Exact cut, crop or zoom | Re-encoded with x264 CRF 17: visually near identical, not bit-identical. |
| GPU turbo | Much faster, slightly larger files. 10-bit sources always use the CPU. |

## Requirements

Windows 10 or 11 (x64) with [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), already part of Windows 11.

The file is not code-signed, so SmartScreen may warn: **More info → Run anyway**. On first run the video engine is unpacked to `%LOCALAPPDATA%\Recorta`.

## Build from source

Needs [Rust](https://rustup.rs) and the Visual C++ Build Tools.

```powershell
./scripts/fetch-ffmpeg.ps1
```

```powershell
cargo build --release
```

Tests: `cargo test -- --include-ignored`. If your folder path is very long, set `CARGO_TARGET_DIR` to a short one.

Built with Rust, [Tauri](https://tauri.app) and plain HTML/CSS/JS.

## License

[GPL-3.0-or-later](LICENSE). Includes [FFmpeg](https://ffmpeg.org) (GPLv3), "essentials" build by [gyan.dev](https://www.gyan.dev/ffmpeg/builds/); source at [ffmpeg.org](https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz).
