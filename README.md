<div align="center">

# gif-lite

**A lightweight, pure-Rust desktop GIF editor for Windows — fast startup, ~6.2 MB single executable, zero runtime dependencies.**

[English](README.md) | [简体中文](README.zh-CN.md)

[![Release](https://img.shields.io/github/v/release/lazy-jig/gif-lite?color=64e5bf&style=flat-square)](https://github.com/lazy-jig/gif-lite/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?style=flat-square)](https://github.com/lazy-jig/gif-lite/releases)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust%20%2B%20egui-orange?style=flat-square)](Cargo.toml)

[Download v0.1.0 for Windows](https://github.com/lazy-jig/gif-lite/releases/latest)

</div>

![gif-lite editor workspace showing 1:1 locked crop overlay, speed controls, and timeline trimming](docs/screenshots/editor-crop-trim.png)

---

## Why gif-lite?

Most everyday GIF edits are simple—adjusting playback speed, cropping to `1:1` or `16:9`, resizing down, trimming extra frames, or turning a set of images or a short clip into a clean GIF—yet traditional editors are either bloated, slow to launch, or require uploading private files online.

**gif-lite** focuses on those high-frequency tasks in a native dark-themed desktop interface built with Rust and `egui`:
- **Single portable `.exe` (~6.2 MB)** — no Electron, no WebView, no installer required.
- **100% local processing** — your GIFs, images, and videos never leave your machine.
- **Spec-compliant GIF compositing** — properly handles incremental sub-frames, transparency, and all GIF disposal methods (`Keep`, `Background`, `Previous`) without ghosting or artifacts.

---

## Key Features

### Speed & Playback Control
- **Three timing modes**: global speed multiplier (`0.25×` – `4.0×` with quick presets), uniform FPS (`1` – `50 FPS`), or uniform frame delay (`20` – `2000 ms`).
- **Per-frame override**: fine-tune the display duration of any individual frame while keeping the rest on the global speed.
- **Loop modes**: infinite loop, play once, or custom repeat count.

### Visual Crop & Resize
- **Interactive canvas crop overlay**: drag corners, edges, or the selection body directly on the live preview with rule-of-thirds guides and outside dimming.
- **Aspect ratio presets**: `Free`, `1:1`, `4:3`, `3:4`, `16:9`, and `9:16` — selecting a ratio centers the largest matching frame and locks proportions while dragging.
- **High-quality resize**: pixel inputs with optional aspect lock, quick scale buttons (`100%`, `75%`, `50%`, `25%`), preset widths (`480 px`, `720 px`), and **Lanczos3** resampling on export.

### Timeline Trimming & Frame Operations
- **Lazy-loaded thumbnail filmstrip**: smooth horizontal scrolling with per-frame index and effective delay readout.
- **Trim range controls**: mark In/Out frames via buttons, inputs, or dual-handle range slider, visually dim excluded frames, and apply trim non-destructively (with Undo/Redo).
- **Frame utilities**: delete single frames, **decimate frames** (keep 1 of every *N* frames while merging skipped durations to preserve playback speed), reverse playback order, and multi-step Undo/Redo (`Ctrl+Z` / `Ctrl+Y`).

### Multi-Format Import & High-Quality Export
- **Open GIF**: file dialog, drag-and-drop onto the window, or pass a file path via CLI / Windows "Open with".
- **Images to GIF**: import one or multiple `PNG`, `JPEG`, `WebP`, or `BMP` images (natural filename sorting, configurable frame delay, fit-with-transparency or cover-crop normalization, create new or append to current timeline).
- **Video to GIF** *(optional external `ffmpeg.exe`)*: extract frames from `MP4`, `MOV`, `MKV`, `WebM`, `AVI`, etc. with start time, duration, target FPS, max width, and frame cap controls to prevent memory spikes.
- **Palette-quantized GIF export**: powered by pure-Rust `imagequant` with configurable quality (`1–100`), max colors (`16–256`), and dithering (`0.00–1.00`), preserving transparency cleanly and reporting before/after file size comparison.

---

## More Screenshots

| Welcome & Drag-and-Drop Launcher | High-Quality Export Dialog |
| :---: | :---: |
| ![Welcome screen](docs/screenshots/home.png) | ![Export dialog](docs/screenshots/export-dialog.png) |

---

## Download & Quick Start

1. Go to the **[Releases](https://github.com/lazy-jig/gif-lite/releases/latest)** page.
2. Download either:
   - **`gif-lite-v0.1.0-windows-x86_64.zip`** (portable archive with binary, README, and license), or
   - **`gif-lite.exe`** directly.
3. Double-click `gif-lite.exe` and drag a GIF, image set, or video into the window (or drag a file onto `gif-lite.exe` itself).

> **Note on Video Import (`ffmpeg.exe`)**
> GIF editing and Image-to-GIF work out of the box with zero dependencies.
> To keep the binary lightweight (~6 MB), Video-to-GIF uses an external `ffmpeg.exe`. `gif-lite` automatically searches:
> 1. Your manually selected path (remembered automatically via **选择 ffmpeg.exe...**),
> 2. `ffmpeg.exe` placed in the same folder as `gif-lite.exe`,
> 3. System `PATH` (e.g., install via `winget install Gyan.FFmpeg`).

> **Note on Windows SmartScreen**
> Because release binaries are currently unsigned, Windows SmartScreen may show a warning on first launch. Click **More info → Run anyway**, or verify the file against `SHA256SUMS.txt` attached to the release—or build directly from source below.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Space` | Play / Pause preview |
| `←` / `→` | Step to previous / next frame |
| `Delete` | Delete current frame |
| `Ctrl + Z` | Undo |
| `Ctrl + Y` | Redo |
| `Mouse Wheel` | Zoom preview canvas at cursor |

---

## Build from Source

Requires Rust (edition 2024, tested with `rustc 1.100.1` on `x86_64-pc-windows-msvc`).

```powershell
git clone https://github.com/lazy-jig/gif-lite.git
cd gif-lite

# Run unit & UI tests
cargo test

# Build optimized release executable
cargo build --release
```

The standalone binary will be produced at `target\release\gif-lite.exe`.

### Tech Stack
- **GUI**: [`eframe`](https://crates.io/crates/eframe) & [`egui`](https://crates.io/crates/egui) (OpenGL/glow native renderer, loads Windows CJK system font `msyh.ttc` / `simhei.ttf`)
- **Imaging & Codecs**: [`gif`](https://crates.io/crates/gif), [`image`](https://crates.io/crates/image) (`Lanczos3` scaling + PNG/JPEG/WebP/BMP), [`imagequant`](https://crates.io/crates/imagequant)
- **Native Dialogs**: [`rfd`](https://crates.io/crates/rfd)

---

## Project Structure

```text
src/
├── main.rs            # Entry point, CLI file open, CJK font loading, eframe setup
├── model.rs           # Project/EditState, CropRect ratio math, speed/trim/history
├── tests.rs           # Codec, compositing, crop, timing & export roundtrip tests
├── codec/
│   ├── gif_io.rs      # Full compositing GIF decoder + imagequant/gif encoder
│   ├── image_io.rs    # Multi-image loader, natural sorting, fit/cover normalization
│   └── video_io.rs    # ffmpeg discovery, argument builder, RAII temp-dir extractor
└── ui/
    ├── mod.rs         # Theme, top toolbar, welcome view, keyboard shortcuts
    ├── viewport.rs    # Preview canvas, zoom/pan, checkerboard, interactive crop overlay
    ├── inspector.rs   # Right panel: speed, crop presets, output resize
    ├── timeline.rs    # Lazy thumbnail filmstrip, trim slider, frame operations
    └── modals.rs      # Import (images/video), export settings, async progress & summary
```

## License

Licensed under the [MIT License](LICENSE).
