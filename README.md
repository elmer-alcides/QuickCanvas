<p align="center">
  <img src="assets/logo.png" alt="QuickCanvas logo" width="88" />
</p>

<h1 align="center">QuickCanvas</h1>

<p align="center">
  Minimalist, low-RAM native infinite canvas for quick diagrams, handwritten notes, and visual thinking.<br />
  <strong>~19 MB RAM</strong> · <strong>5.9 MB portable binary</strong> · <strong>Zero external dependencies</strong>
</p>

<p align="center">
  <strong>English</strong> · <a href="README.es.md">Español</a>
</p>

---

## Preview

### Dark Mode — Low-RAM Architecture, Settings Panel & Bubble Dock

![QuickCanvas Dark Mode](docs/screenshots/dark-mode.png)

### Light Mode — Memory & Binary Optimization, Right-Click Quick Menu & Full Dock

![QuickCanvas Light Mode](docs/screenshots/light-mode.png)

---

## Quick Start

### Option 1: Portable Executable (Windows)

1. Download or copy `QuickCanvas.exe` to any local folder (e.g., `C:\Users\<you>\Apps\QuickCanvas.exe`).
2. Double-click to launch — no installer or runtime required.
3. Optional: right-click the taskbar icon and choose **Pin to taskbar**.

Preferences and drawings are stored automatically in `%APPDATA%\QuickCanvas\`.

### Option 2: Build from Source

**Prerequisites:** [Rust](https://rustup.rs/) (stable) and `rc.exe` (Windows SDK) or `llvm-rc` (for cross-compiling from Linux/WSL).

```bash
# Run unit tests
cargo test

# Native Windows release build
cargo build --release

# Cross-compile for Windows from Linux / WSL (requires cargo-xwin + llvm-rc)
cargo xwin build --release --target x86_64-pc-windows-msvc
```

The optimized executable is generated at `target/release/quickcanvas.exe` (or `target/x86_64-pc-windows-msvc/release/quickcanvas.exe`).

---

## Capabilities

| Area | Included |
| :--- | :--- |
| **Infinite Canvas** | Smooth pan, cursor-centered zoom (`25%`–`400%`), ephemeral frameless Zoom HUD, 4 paper styles (`Grid`, `Notebook`, `Dots`, `Blank`). |
| **Drawing & Vectors** | Pen, Marker, and Highlighter with EMA mouse smoothing; Arrow, Rectangle, Circle, Line (`Shift` snap); inline Text (`T`); clipboard image paste (`Ctrl+V`). |
| **Editing** | Click/marquee selection, group drag, 4-corner proportional resize, Object Eraser (`E`), and 60-step Undo/Redo. |
| **Adaptive Themes** | High-contrast ink pairs that automatically adjust between Light and Dark modes, custom `#HEX` swatches, and reactive Windows 11 titlebar. |
| **Flexible UI** | `Bubble` (default), `Full`, `Compact`, and `Auto-hide` docks; `Top/Bottom/Left/Right` placement; right-click Quick Menu at cursor; direct `Customize Toolbar` mode; Focus Mode (`Ctrl+H`). |
| **Persistence** | Restores window size, position, and preferences (`config.toml`); debounced atomic auto-save of vector scenes and PNG images (`scene.json` + `media/`). |

---

## Architecture & Design Decisions

```text
src/
├── main.rs          # Entry point, restored window geometry, embedded window icon
├── app.rs           # Application state, dock layouts, settings popover, shortcuts
├── theme.rs         # Pre-blended sRGB Light/Dark palettes & adaptive ink pairs
├── win_frame.rs     # Windows 11 DwmSetWindowAttribute titlebar & border sync
├── config.rs        # Preferences & window geometry persistence (config.toml)
├── scene.rs         # Atomic scene persistence & bounded LRU image cache
├── clipboard.rs     # Native clipboard RGBA image import (arboard)
├── canvas/mod.rs    # Infinite viewport rendering, frustum culling, cursor logic
├── domain/          # Pure, testable camera, stroke smoothing, and vector elements
└── ui/              # Embedded Lucide SVG icons & procedural supersampled app icon
```

| Decision | Choice | Rationale |
| :--- | :--- | :--- |
| **Language & UI** | Rust + `iced` 0.13 | Native binary startup, memory safety, and Elm-style predictable state updates without Electron/WebView overhead. |
| **Renderer** | `tiny-skia` (CPU) over `wgpu` | Eliminated DX12 GPU driver residency, cutting runtime memory **15×** (from `~287 MB` to `~19 MB` Working Set) and halving binary size (`5.9 MB`). |
| **Large Canvas RAM** | Frustum culling + LRU cache | Off-screen vectors are skipped before draw; pasted images live on disk as PNGs and only up to 8 visible images stay decoded in RAM. |
| **Color Accuracy** | Pre-blended opaque sRGB surfaces | Avoids washed-out linear-space alpha blending artifacts on floating panels and borders. |
| **Persistence** | Atomic temp-file rename | Writes `scene.json` after a 500 ms debounce (and on close) via temp-file swap to prevent corruption on unexpected exits. |
| **Windows Integration** | `build.rs` + `dwmapi.dll` | Embeds a multi-resolution `.ico` (`16`–`256 px`) in the PE binary and syncs the native titlebar with theme changes. |

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `V` / `P` / `M` / `H` / `E` | Select / Pen / Marker / Highlighter / Eraser |
| `A` / `R` / `O` / `L` / `T` | Arrow / Rectangle / Circle / Line / Text |
| `Space` + Drag / Middle Click | Pan canvas |
| `Ctrl` + Wheel / `Ctrl` + `0` | Zoom at cursor / Reset zoom to 100% |
| `Right Click` | Open Quick Menu at cursor |
| `Ctrl+V` | Paste image from clipboard |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `Ctrl+H` / `Esc` | Toggle Focus Mode / Exit Focus Mode or cancel |
| `Delete` / `Backspace` | Delete selected elements |
