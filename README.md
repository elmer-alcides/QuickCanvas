# QuickCanvas

Minimalist, low-RAM (~19 MB) native infinite canvas app built with Rust and `iced` (`tiny-skia`).

## Features
- **Infinite vector canvas** with pan (`Space` / middle-click), cursor-centered wheel zoom, and frameless ephemeral Zoom HUD.
- **4 paper styles:** Grid, Notebook (ruled + margin), Dots, Blank.
- **Adaptive Light & Dark themes** with reactive Windows 11 titlebar (`DwmSetWindowAttribute`) and high-contrast ink pairs.
- **Mouse-friendly drawing:** Pen, Marker, Highlighter with configurable EMA smoothing, `S/M/L` widths, and custom `#HEX` palette.
- **Vector elements:** Arrow, Rectangle, Circle, Line (`Shift` snap), inline Text (`T` / double-click to edit), and clipboard image paste (`Ctrl+V`).
- **Selection & editing:** Marquee/click select, group move, 4-corner proportional resize, Object Eraser (`E`), and bounded `Undo/Redo`.
- **Customizable UI:** `Bubble` (default at Bottom) + Right-click quick menu, `Full`, `Compact`, `Auto-hide`, `Top/Bottom/Left/Right`, direct `Customize Toolbar` mode, and Focus Mode (`Ctrl+H` / `Esc`).
- **Persistence & low RAM:** Window geometry and preferences saved in `config.toml`; canvas auto-saved to `scene.json` with disk-backed LRU PNG image cache and viewport frustum culling.

## Build

```bash
# Run unit tests
cargo test

# Build native Windows executable from WSL (requires cargo-xwin)
cargo xwin build --release --target x86_64-pc-windows-msvc
```
