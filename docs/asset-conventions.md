# Asset Conventions — REDÓ Stardom

## Directory Structure

```
assets/
├── fonts/           # Font files (.otf, .ttf)
├── sprites/         # All pixel art
│   ├── characters/  # Character art (portraits, expressions, outfits)
│   ├── backgrounds/ # Full-screen backgrounds
│   ├── ui/          # UI components (buttons, panels, bars, frames)
│   └── icons/       # Small icons (16×16, 24×24)
├── audio/
│   ├── bgm/         # Background music
│   └── se/          # Sound effects
└── animations/      # Sprite sheets or frame sequences

data/                # Game content definitions (RON format, separate from assets)
```

## Canvas & Art Pipeline

- 場景畫布 **512×384**，整數 **2×** 放大到 1024×768 視窗（相機 orthographic scale 0.5，`ImagePlugin::default_nearest()`）。所有場景座標（`assets/scenes/*.ron`）都用畫布像素、左上角為原點
- 美術用 codex CLI 生圖：`tools/art/gen.sh <name>...` 讀 `tools/art/prompts/<name>.txt`（第一行可寫 `ref: <圖>...` 帶參考圖），原圖輸出到 `tools/art/raw/`（不進版控）
- 原圖用 `uv run tools/pixelize.py` 轉成遊戲素材：
  - `bg`：裁成 4:3、縮到 512×384、減到 64 色
  - `sprite`：洋紅（#FF00FF）背景去背、裁切、縮到指定高度（立繪 250px、48 色）。去背只認純洋紅和緊鄰它的邊緣色，角色身上的紫色不會被挖掉；提示詞仍應避免角色穿洋紅色
  - `sheet`：切出 R×C 格，依頭部中心與最低點對齊，排成等大格子（坐姿 4×2、格 44×50；秘書 2×4、格 80×76）
- 檔名：`backgrounds/title.png`、`backgrounds/ceremony-stage.png`、`backgrounds/office-<tier>.png`、`backgrounds/location-<slug>.png`、`backgrounds/city-map.png`、`characters/<slug>-portrait.png`、`characters/<slug>-seated.png`、`characters/secretary-sheet.png`、`ui/prop-*.png`。角色 slug 對照在 `assets/scenes/characters.ron`

## Naming Conventions

### General Rules

- **All lowercase**, words separated by **hyphens** (`kebab-case`)
- **English only** — no CJK characters in file/directory names
- No spaces, no underscores (except legacy `data/` RON files)
- Keep names short but descriptive

### Sprites

```
{category}/{subject}-{variant}-{state}.png

# Characters
sprites/characters/artist-001-neutral.png
sprites/characters/artist-001-happy.png
sprites/characters/artist-001-outfit-casual.png
sprites/characters/artist-001-thumb.png         # Thumbnail/icon

# Backgrounds
sprites/backgrounds/title.png            # title screen and ending card (keep the upper middle plain for the logo)
sprites/backgrounds/office-starter.png
sprites/backgrounds/office-luxury.png
sprites/backgrounds/ceremony-stage.png   # award night, drawn dimmed under the names
# egui screens load these through widgets::BACKDROPS; a missing file keeps the painted stand-in

# Event pictures (CG) — 320×240, shown at 2×; no clear faces (the cast artist varies)
sprites/events/event-typhoon.png

# Mini-game backgrounds — 512×384 full screen, no people; lower middle kept plain
# (one per game, named in ui/minigame.rs `background`); props drawn in front of the artist
sprites/minigames/mg-stage.png
sprites/minigames/prop-podium.png
sprites/minigames/crowd.png        # extras: 2 rows × 4 (fans; paparazzo ×2, reporters), order in `Extra`

# Action sheets — standing chibi, 3 rows × 4 columns (frame order: ui/minigame.rs `Frame`)
sprites/characters/lin-menghua-action.png

# Weekly activity scenes — 320×240, no people; shown cropped behind the artist's bust
# in the "this week" show (slugs listed in ui/week_show.rs SCENES; a job can name
# its own scene with JobDef.scene, checked by stardom_core::validate)
sprites/events/act-vocal.png

# Sound effects — synthesized by tools/sfx.py (8-bit square/triangle/noise), Ogg Vorbis
# (names listed in redo-stardom/src/audio.rs Sfx; a test checks every file exists)
audio/se/click.ogg

# UI
sprites/ui/btn-normal.png
sprites/ui/btn-hover.png
sprites/ui/btn-pressed.png
sprites/ui/btn-disabled.png
sprites/ui/panel-frame.png
sprites/ui/bar-skill.png
sprites/ui/bar-stress.png

# Icons
sprites/icons/activity-training.png
sprites/icons/activity-gig.png
sprites/icons/skill-vocal.png
sprites/icons/image-pure.png
sprites/icons/award-golden-melody.png
```

### Audio

```
# BGM — named after the screen it plays on; full list in docs/bgm.md
audio/bgm/title.ogg
audio/bgm/office.ogg
audio/bgm/location-cafe.ogg      # optional, falls back to location.ogg
audio/bgm/minigame-rhythm.ogg    # optional, 120 BPM, falls back to minigame.ogg

# SE — action-based naming
audio/se/click.ogg
audio/se/tab-switch.ogg
audio/se/week-advance.ogg
audio/se/money-gain.ogg
audio/se/money-spend.ogg
audio/se/crisis-alert.ogg
audio/se/award-win.ogg
audio/se/sign-artist.ogg
```

### Animations (Sprite Sheets)

```
animations/{subject}-{action}-{frames}f.png

animations/logo-intro-24f.png          # 24-frame sprite sheet
animations/week-flip-12f.png
animations/ceremony-reveal-16f.png
```

## File Formats

| Type | Format | Rationale |
|------|--------|-----------|
| Pixel art | **PNG** | Lossless, transparency support, standard for pixel art |
| Backgrounds | **PNG** | Same — no lossy compression for pixel art |
| BGM | **OGG Vorbis** (.ogg) | Open format, good compression, Bevy native support |
| Sound effects | **OGG Vorbis** (.ogg) | Consistent with BGM; WAV acceptable for very short clips |
| Fonts | **OTF** or **TTF** | Already using OTF (Fusion Pixel) |
| Sprite sheets | **PNG** | Single image, uniform grid, documented frame count |

Avoid: JPEG (lossy artifacts ruin pixel art), MP3 (licensing), BMP (no compression).

## Pixel Art Specifications

- **Target resolution**: 1024×768 (XGA, 4:3)
- **Art style**: PC-98 fine pixel art (日本 9801 精細像素風)
- **Color palette**: TBD — will define a unified palette to ensure visual consistency
- **No anti-aliasing** on sprite edges — keep pixels crisp
- **Transparency**: Use PNG alpha channel, not a magic color key
- **Scaling**: Assets drawn at 1× native resolution; no sub-pixel rendering

### Size Guidelines

| Asset Type | Typical Size | Notes |
|------------|-------------|-------|
| Character portrait (half-body) | ~256×384 | Displayed in central panel |
| Character thumbnail | 48×48 | Sidebar roster |
| Icons | 16×16 or 24×24 | Pick one per icon set for consistency |
| Background | 1024×768 | Full screen |
| UI button | Variable width × 24~32h | 9-slice preferred |
| Sprite sheet frame | Uniform grid | Document cell size in filename or metadata |

## Character Art — Modular Layer System

To reduce workload, character art uses composable layers:

```
Layer stack (bottom to top):
  1. Body base (pose, silhouette)
  2. Outfit layer (swappable clothing)
  3. Expression layer (face region only)
```

File naming for layers:

```
sprites/characters/artist-001-base.png
sprites/characters/artist-001-expr-neutral.png
sprites/characters/artist-001-expr-happy.png
sprites/characters/artist-001-outfit-casual.png
sprites/characters/artist-001-outfit-formal.png
```

Composite rendering happens at runtime (or pre-composited if performance demands).

## Licensing & Attribution

- **All game-original assets**: Created specifically for REDÓ Stardom
- **Third-party assets**: Must be compatible with game distribution
  - Record license in a `LICENSE-{AssetName}.txt` file alongside the asset
  - Example: `assets/fonts/LICENSE-FusionPixel-OFL.txt` (already exists)
- **No copyrighted material** from the original 明星志願 series

## Loading Strategy

Current prototype uses `include_bytes!()` to embed fonts at compile time.

For the full asset pipeline (Phase 5B+):
- Use **Bevy's asset system** (`AssetServer::load()`) for runtime loading
- Keep `assets/` at the workspace root — Bevy's default asset path
- Asset hot-reloading during development for rapid iteration
- Consider asset packing (e.g., texture atlas) for release builds

## Data Files (Existing Convention)

Game content in `data/` follows existing patterns:

```
data/{category}/default_{category}.ron    # Built-in content sets
data/{category}/sample_{entity}.ron       # Example/template files
```

Art and audio assets referenced from RON definitions will use relative paths from `assets/`:

```ron
// In a GigDef, for example:
(
    name: "金曲獎表演",
    icon: "sprites/icons/gig-music.png",
    success_sfx: "audio/se/gig-success.ogg",
)
```
