# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

# REDÓ Stardom

## Project Overview

REDÓ Stardom 是一款明星經紀模擬遊戲，靈感來自經典 DOS 遊戲《明星志願》系列。
目前處於 v0.1.1 可玩原型階段：場景式畫面（辦公室、城市地圖、地點 AVG），有年度大獎典禮、結局與藝人個別尾聲、三格存檔。

## Architecture

**Two-layer Cargo workspace:**

- `crates/stardom-core/` — 純 Rust library，零 Bevy 依賴。所有遊戲邏輯、數值模型、資料載入。可獨立 `cargo test`。
- `crates/redo-stardom/` — Bevy 0.18 app，負責 UI 渲染、輸入處理。依賴 stardom-core。

**Game Core 的 API 邊界：**
- Presentation 層透過 `GameCommand` enum 驅動所有遊戲邏輯
- Presentation 層從 `GameState` struct 讀取所有狀態
- 兩層之間不共用 Bevy 類型

## Tech Stack

- Rust 1.94, edition 2024
- Bevy 0.18 + bevy_egui 0.39
- serde + ron (遊戲資料) + toml (設定)
- rand 0.9
- Fusion Pixel Font 12px (OFL-1.1)

## Key Conventions

### Code

- 遊戲內容全部資料驅動：`data/` 目錄下的 RON 檔案定義所有藝人、訓練、打工、通告、獎項、危機、服裝
- 設定用 TOML：`config/settings.toml`
- 新增資料類型時在 `types.rs` 的 `id_newtype!` 巨集加 ID type
- 重複的 clamp 邏輯用 `attribute.rs` 的 `clamp_fields!` 巨集
- `ProfessionalSkills` 有 `get/get_mut/apply_gain/apply_loss` 方法，不要在其他地方重複 match SkillTarget

### Scene（Bevy 2D sprites）

畫面是像素場景 + egui 疊加，而不是 egui 面板：

- `scene/`：Bevy 2D sprite 畫 **512×384 畫布**，相機 scale 0.5 整數放大到 1024×768；畫布 1px = egui 2pt（`ui::office::screen()` 換算）
- `CurrentScene` resource 決定目前是 `Office` / `Map` / `Location(id)`；`sync_scene` 在場景或辦公室等級變更時重建 sprite
- 熱區、座位、白板、獎盃等座標放在 `assets/scenes/{office,map,characters}.ron`（畫布像素，左上原點），不寫死在程式碼；點擊判定由 egui 系統自己做，不用 bevy_picking
- 角色顯示名稱 → 素材 slug 的對照在 `assets/scenes/characters.ron`；劇本的 speaker 名稱要在這裡才會出立繪
- `AssetPlugin.file_path` 設為 `<cwd>/assets`，和 `data/` 一樣必須在 repo 根目錄執行

### UI (bevy_egui)

InGame 的 egui 系統用 `.chain()` 串接，各自在不是自己場景時 early return：
```
office_ui → city_map_ui → avg_ui → ending_ui → ceremony_ui → events_ui → week_report_ui
```

- 字型在 `Update` schedule 第一幀載入（不是 Startup，因 egui context 尚未就緒）
- UI 系統放在 `EguiPrimaryContextPass` schedule（不是 `Update`）
- `run_if` 條件放在系統函式內部（early return），不用 `.run_if()`，因為與 `.chain()` 衝突
- egui ctx 取得用 `let Ok(ctx) = contexts.ctx_mut() else { return; };`
- 視覺風格（PC-98 色盤、雙線框、像素圖示）集中在 `ui/theme.rs`（色盤常數、`apply_style`、`boxed`/`titled` 框）與 `ui/widgets.rs`（像素圖示、量表、雷達圖、程序化頭像、`tile`/`game_button`、夜景背景、`card_grid`）；新畫面沿用這兩個模組，不要直接用 egui 預設按鈕
- 字級只用 12 / 18 / 24 / 48（`theme::FONT_*`），維持 12px 點陣字的整數倍縮放
- `widgets::portrait` 有立繪就裁頭肩部位顯示（`ui::register_portraits` 載入後註冊成 egui 貼圖），沒有立繪的角色才用程序化頭像
- AVG 對話（`ui/avg.rs`）播 `GameState.script_queue` 的第一則劇本；佇列空了才顯示地點選單（接通告／服裝／邀請／離開）。有劇本、週結算或危機時，辦公室與地圖的點擊都會被擋住
- 週結算與危機事件用 `egui::Modal`；頒獎典禮（`ui/ceremony.rs`）等週結算關閉後才顯示，危機再等典禮結束
- 卡片格狀排版用 `widgets::card_grid`（固定大小 + 裁切），避免卡片在 `Grid`/`Frame` 中被內容撐爆

### Game Loop

遊戲迴圈的流程（每週）：
1. 玩家點窗外的藝人安排活動（寫入 `WeekPlan`，不立即生效）；拿車鑰匙出門到地圖，經紀人每週有 7 天（`Calendar.day`），每去一個地點用掉一天（接通告、買衣服、遇到候選人與劇情都在地點發生）
2. 全部安排完後點桌曆推進一週
3. `execute_week()`: 快照狀態 → 逐一發送 GameCommand → AdvanceWeek → 比對前後差異 → 產生 WeekReport
4. 顯示結算報表（卡片逐張出現），按「確定」或 Enter／空白鍵關閉；動畫未播完時按鍵會先跳過動畫
5. 下一週開始：天數重設、奇數週重抽通告看板（`gig_board`）、排入 WeekStart 劇本

破產或三年期滿時排入一則 `Ending` 劇本；期滿時後面再接每位藝人的 `Epilogue` 尾聲，全部播完由 `ui/ending.rs` 顯示結局標題卡。年度大獎每個獎每年一次、只有一位得主，結果放在 `GameState.pending_ceremonies` 給典禮畫面播。存檔三格 `saves/slot{1,2,3}.ron`（秘書視窗存、主選單「繼續遊戲」選格讀），路徑和 `data/` 一樣相對於 cwd。

經濟：通告酬勞由公司依藝人的 `commission_rate` 抽成入帳（`game::company_cut`），打工收入全額入帳；每週扣 `base_weekly_upkeep`（房租）加辦公室等級的維護費。數值依據見 `docs/balance.md`。

### Data Files

```
data/
├── artists/         # ArtistDefinition (sample) + ArtistProspect (recruitable)
├── awards/          # AwardDef (3 default awards)
├── crises/          # CrisisDef (3 default crises)
├── gigs/            # GigDef (12 gigs, 2 per category)
├── jobs/            # JobDef (3 default jobs)
├── locations/       # LocationDef (7 map locations, services, host)
├── offices/         # OfficeUpgradeDef (3 tiers)
├── outfits/         # OutfitDef (4 default outfits)
├── photoshoots/     # PhotoShootDef (3 photo shoots)
├── scripts/         # Vec<ScriptDef> per file (story_*.ron: 4 artist arcs, misc, endings, epilogues)
├── training/        # TrainingDef (3 default trainings)
└── trips/           # TripDef (3 trips)
```

### Brand

- 系列：REDÓSCOVERY（全大寫正式）/ Redóscovery（一般文字）
- 遊戲：REDÓ Stardom
- 程式碼/URL：`redoscovery` / `redo-stardom`（無附加符號）
- ADR-001 記錄完整規範

## Testing

```bash
cargo test --workspace          # 168 tests
cargo test -p stardom-core      # 只跑 core（不必編 Bevy，快很多）
cargo test -p stardom-core gig_pool::        # 跑單一模組
cargo test -p stardom-core generate_pool_filters_by_rotation  # 跑單一測試
cargo clippy --workspace -- -D warnings
cargo fmt --check --all
cargo run -p redo-stardom       # 啟動遊戲（必須在 repo 根目錄執行）
env REDO_STARDOM_SHOTS=<dir> cargo run -p redo-stardom  # 自動巡覽各畫面並存截圖後結束
cargo run -p stardom-core --example balance --release [局數]  # 三年平衡模擬（策略 × 單人/滿編）
```

- 美術流程：`tools/art/gen.sh <name>...`（codex 生圖，提示詞在 `tools/art/prompts/`）→ `uv run tools/pixelize.py bg|sprite|sheet ...` 轉成像素素材，細節見 `docs/asset-conventions.md`
- `stardom-core` 的 `lib.rs` 有一個測試會解析 `data/**` 下所有 RON 並檢查交叉引用（劇本 speaker 白名單、節點跳轉、地點 slug 等）；新增資料檔要在該測試登記
- 截圖巡覽在 `redo-stardom/src/dev_capture.rs`，改 UI 後用它產生截圖檢查；各版 UI 截圖依序存在 `docs/screenshots/NN-<名稱>/`（索引見該目錄 README），改版後新增一組。

- 測試都是各模組內的 `#[cfg(test)] mod tests`，沒有 `tests/` 整合測試目錄。
- **資料以相對路徑載入**：`redo-stardom/src/data_loading.rs` 用 `data/...` 相對於 cwd 讀 RON；讀檔或解析失敗只會 `eprintln!` 警告並回傳空 `Vec`，不會 panic。改了 RON 後遊戲內容突然變空，先看 stderr。
- `training` / `jobs` 兩個 catalog 不在 `GameState` 內，而是放在 Bevy resource `GameCatalogs`，由 UI 在送 `GameCommand` 時 inline 帶入定義。
- 字型用 `include_bytes!` 編進執行檔（`assets/fonts/fusion-pixel-12px-zh_hant.otf`），而 `.gitignore` 排除了 `assets/fonts/*.otf`；乾淨 clone 缺這個檔會讓 `redo-stardom` 編譯失敗（見 `assets/fonts/README.md`）。

## Important Files

| 檔案 | 說明 |
|------|------|
| `crates/stardom-core/src/game.rs` | GameState, GameCommand, advance_week() — 遊戲核心 |
| `crates/stardom-core/src/types.rs` | 所有 ID newtypes, Money, Activity |
| `crates/redo-stardom/src/ui/mod.rs` | UI 系統註冊與排序 |
| `crates/redo-stardom/src/ui/theme.rs` / `widgets.rs` | 視覺主題與共用遊戲風格元件 |
| `crates/stardom-core/src/location.rs` | 地點定義與服務（通告類別、購物、挖角） |
| `crates/redo-stardom/src/scene/mod.rs` | 像素場景：sprite 生成、座位／秘書動畫、白板、立繪 |
| `crates/redo-stardom/src/ui/office.rs` | 辦公室熱區與視窗（藝人卡、帳簿、秘書） |
| `crates/redo-stardom/src/ui/city_map.rs` / `avg.rs` | 城市地圖、地點 AVG 對話與選單 |
| `crates/redo-stardom/src/ui/panels.rs` | 藝人、通告、商店、簽約等共用面板內容 |
| `crates/redo-stardom/src/ui/advance.rs` | execute_week() |
| `docs/superpowers/specs/2026-11-14-scene-ui-design.md` | 場景式 UI 設計（地點、劇本表、素材清單） |
| `docs/devlog/` | 開發歷程：決策與畫面演變 |
| `crates/redo-stardom/src/ui/week_plan.rs` | 活動安排暫存（deferred execution） |
| `docs/architecture.md` | 架構總覽（兩層結構、UI 面板對應、模組分工） |
| `docs/superpowers/specs/` | 設計規格（early-stage，程式碼為準） |
| `config/settings.toml` | 可調整的遊戲設定 |
| `docs/balance.md` | 數值目標、平衡模擬結果與調整紀錄 |
| `BACKLOG.md` | 待辦清單（roadmap / 隨手記，見下方 Backlog 一節） |

## Known Issues

- Fusion Pixel 12px 繁中覆蓋率 92%，部分罕用字可能缺字

## Backlog

待辦落點對齊全域分層規範（見 `~/.claude/CLAUDE.md` 的「Backlog / 待辦備忘」）：

- **L1 — 根目錄 `BACKLOG.md`**：唯一的待辦清單，含 v0.1.1 roadmap 與隨手記。格式 `- [ ] 標題 — 一句說明（YYYY-MM-DD）`，可按主題分區。
- **L2 — `docs/backlog/<slug>.md`**：某項確定要做、需要寫設計或要對應 issue 時，從 `BACKLOG.md` 移出獨立成檔（kebab-case，可加 `status`/`created`/`issue` frontmatter）。目前尚無 L2 項目。
- **備忘 / 踩坑 / 方向**不進 backlog：放專案 memory（`~/.claude/projects/*/memory/`）或本檔的 Known Issues。
