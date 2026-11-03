# OSC ARGB Layer Export — Test-only CEF Tool

## Purpose
Export **actual NVIDIA OSC.exe CEF-rendered pixels** as independent, full-canvas RGBA PNGs:

- `osc-topbar.png`: `nv-osc-top-bar` including NVIDIA icons/text.
- `bg.png`: `#nv-osc-background` including live CSS background / Canvas / Glow state.
- `main-menu.png`: `.main-menu-container` including NVIDIA md-* tiles, icons, text, status and hover/focus outlines.

No AI generation, Windows desktop capture, alpha reconstruction by chroma-key, or cropping an already composed frame. The tool connects to NVIDIA OSC's **existing CEF 73 OSR** page over local CDP, hides unwanted DOM elements **before each CEF render**, captures each resulting CEF compositor surface as RGBA PNG, and restores original CSS / native visibility.

## Requirements
- Windows AORUS-DESKTOP, running NVIDIA OSC.exe; Node.js 22+.
- CEF DevTools enabled on `127.0.0.1:59099` (live config `debugPort`).
- Native OSC same-origin page `http://localhost:59011/index.html`.
- The OSC Native toggle endpoint `http://127.0.0.1:59013`.
- No external Node/npm dependencies, no production binary rebuild or deployment.

## Usage (PowerShell)
```powershell
$root = 'C:\My Project\NVIDIA-Shadowplay'
$tool = "$root\Project\Overlay On-Screen Control\NVIDIA OSC\tools\argb-layer-export"
node --check "$tool\export-cef-layers.cjs"
node "$tool\export-cef-layers.cjs" --show-if-hidden --out "$root\build_test\OSC-Layers"
node "$tool\verify-cef-layers.cjs" "$root\build_test\OSC-Layers"
```

By default, without `--show-if-hidden`, the tool **refuses** export unless Main Menu is currently shown. The opt-in flag requests the official native OSC `/show` route, then restores hidden state via `/hide` if it opened the menu. It never kills, restarts, or overwrites NVIDIA OSC.exe.

A CSS visibility-isolation style is used only during capture, with a fail-safe 15-second timer. It preserves relevant DOM ancestors and captures Main Menu **first** to retain the live focus/hover highlight. Text and symbols are rasterized by the existing NVIDIA assets/fonts.

## Alpha and coordinate integrity
- Buffer is CEF compositor PNG `RGBA` channel ordering, 8 bits per channel, **straight/unassociated alpha**.
- Known `rgba(255,0,0,.5)` calibration returned `[255,0,0,128]` and **not** premultiplied `[128,0,0,128]`.
- Live device resolution: 1680 x 1050; CSS viewport 1920 x 1200; DPR 0.875.
- Each output is a **full canvas**, anchored at (0,0); no per-element crops or positional shifts.
- Transparent pixels are checked for nonzero RGB data; currently 0 leaks.
- `layer-manifest.json` stores offsets, hashes, format, source, and QA comparison.
- Exact alpha compositing and overlays should use **bg -> main-menu -> osc-topbar**.

## Recomposition
`verify-cef-layers.cjs` reads the **actual exported PNGs** and original CEF verification frame. It alpha-composites the layers and emits:
- `_verification/reconstructed.png`
- `_verification/difference-heatmap.png`
- `_verification/qa-summary.json`

Current v2 verified: mean absolute channel error **0.0113** (on 0..255), max summed per-pixel error **4.15** across RGBA channels, **0 pixels** with total error above 12.

## Limits / scope
- This is the **CEF compositor-surface extraction route**, not a direct binary dump of the native OnAcceleratedPaint D3D11 shared-texture bytes. The screenshot API is used internally **on three separately rendered transparent CEF states**, never on a desktop/game screenshot or an already composited screenshot crop.
- A CEF capture changes the live menu's **temporary render visibility** for a few seconds; run when convenient. Normal OSC production code/config/FPS paths remain unchanged after cleanup.
- PNG contains the currently selected background mode and current frame, not every possible background mode. Re-export when changing classic/website or V5 layout.
- Full exactness during JS-animated particles may require a fixed render-time hook. Current captured background is NVIDIA classic, opacity 50%.
