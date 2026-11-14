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
- `crates/stardom-editor/` — 獨立的資料編輯器（eframe 0.33，和 bevy_egui 同一版 egui）。用 core 型別讀 `data/` 的 RON，轉成 JSON 樹做表單編輯，存檔前轉回型別檢查、保留檔頭註解，存完跑 `validate::validate`。第一次存某個檔會依 RON pretty 格式整份重排（內容不變，`convert.rs` 的往返測試保證）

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
- 事件劇本 `any_artist: true` 會在觸發時挑一位符合條件的藝人當主角，文字裡的 `{name}` 由 `GameState::script_text` 代入；事件圖 `cg` 在 `assets/sprites/events/`，由 `ui::register_event_cgs` 註冊成 egui 貼圖，AVG 播放時取代立繪（設計見 spec「事件」一節）
- `AssetPlugin.file_path` 設為 `<cwd>/assets`，和 `data/` 一樣必須在 repo 根目錄執行

### UI (bevy_egui)

InGame 的 egui 系統用 `.chain()` 串接，各自在不是自己場景時 early return：
```
office_ui → city_map_ui → avg_ui → ending_ui → ceremony_ui → events_ui → renewal_ui → minigame_ui → week_show_ui → week_report_ui → transition_ui
```

音效：UI 程式用 `audio::play(ctx, Sfx::…)`（或只播一次的 `audio::play_once(ctx, key, …)`）把音效排進 egui context，`audio::play_sfx` 每幀播出；`widgets::game_button`／`tile` 點擊自帶 Click。音效檔由 `uv run tools/sfx.py` 合成（方波／三角波，需 ffmpeg）到 `assets/audio/se/`，是暫代音，使用者會換成素材庫的音效（清單與替換方式見 `docs/sfx.md`；換過之後不要再跑 `sfx.py`），秘書視窗可關（`Preferences.sound`）。背景音樂在 `bgm.rs`：`pick` 依最上層的畫面選曲（`Bgm` 決定檔名，個別地點與小遊戲可選配、缺檔退回上一層），`assets/audio/bgm/<檔名>.ogg` 啟動時掃描並預載，沒檔就靜音；曲目清單、規格與替換方式見 `docs/bgm.md`，秘書視窗可關（`Preferences.music`）。截圖巡覽會關掉音效與音樂。

`transition_ui`（`ui/transition.rs`）在 `CurrentScene` 改變時從黑幕分 4 階淡入（0.32 秒），畫在 Foreground 圖層蓋過所有視窗。

- 字型在 `Update` schedule 第一幀載入（不是 Startup，因 egui context 尚未就緒）
- UI 系統放在 `EguiPrimaryContextPass` schedule（不是 `Update`）
- `run_if` 條件放在系統函式內部（early return），不用 `.run_if()`，因為與 `.chain()` 衝突
- egui ctx 取得用 `let Ok(ctx) = contexts.ctx_mut() else { return; };`
- 主選單（與結局標題卡）和頒獎典禮的全螢幕背景是 `sprites/backgrounds/title.png`、`ceremony-stage.png`（`widgets::BACKDROPS`，由 `ui::register_backdrops` 註冊），缺檔時改畫程式夜景與紅幕
- 視覺風格（PC-98 色盤、雙線框、像素圖示）集中在 `ui/theme.rs`（色盤常數、`apply_style`、`boxed`/`titled` 框）與 `ui/widgets.rs`（像素圖示、量表、程序化頭像與照片、`tile`/`game_button`、夜景背景、`card_grid`）；新畫面沿用這兩個模組，不要直接用 egui 預設按鈕
- 字級只用 12 / 18 / 24 / 48（`theme::FONT_*`），維持 12px 點陣字的整數倍縮放；每種字級對應一個角色（48 標題卡、24 視窗標題、18 卡片標題／名字／對話、其餘含數字一律 12）
- 文字顏色照 `theme.rs`「Text colours」的角色用（`TEXT_HI`／`TEXT`／`TEXT_DIM`／`TEXT_FAINT`／`GOLD`／`UP`／`DOWN`，紙面用 `PAPER_*`，增減用 `theme::delta_color`）；ROSE、MINT、SKY 等強調色只給圖示、按鈕、特效，不當文字色。小標籤 `widgets::chip` 依意義用 `CHIP_INFO`／`CHIP_REQ`／`CHIP_GOOD`／`CHIP_BAD`
- 數值一律用量條呈現，不用文字或字元格（資料表的 `paper_bar`、技能依 E–S 等級分段）
- 藝人資料卡上半是擬物的檔案夾（`ui/profile.rs`：牛皮紙夾、迴紋針夾的照片、公司印章、藍筆手寫欄位、打字機評估表與紅筆圈的技能評等 E–S），下半是本週行程與服裝；顏色用該檔自己的紙張與墨水色，不用 PC-98 色盤
- `widgets::portrait` 有立繪就裁頭肩部位顯示（`ui::register_portraits` 載入後註冊成 egui 貼圖），沒有立繪的角色才用程序化頭像
- AVG 對話（`ui/avg.rs`）播 `GameState.script_queue` 的第一則劇本；佇列空了才顯示地點選單（接通告／服裝／邀請／離開）。有劇本、週結算或危機時，辦公室與地圖的點擊都會被擋住
- 週結算與危機事件用 `egui::Modal`；頒獎典禮（`ui/ceremony.rs`）等週結算關閉後才顯示，危機再等典禮結束
- 卡片格狀排版用 `widgets::card_grid`（固定大小 + 裁切），避免卡片在 `Grid`/`Frame` 中被內容撐爆

### Game Loop

遊戲迴圈的流程（每週）：
1. 玩家點窗外的藝人安排活動（寫入 `WeekPlan`，不立即生效）；拿車鑰匙出門到地圖，經紀人每週有 7 天（`Calendar.day`），每去一個地點用掉一天（接通告、買衣服、遇到候選人與劇情都在地點發生）
2. 全部安排完後點桌曆推進一週
3. 若本週有通告結束（新排的一週通告或進入最後一週的通告，`ui::minigame::finishing_stages`），先逐場玩小遊戲（`ui/minigame.rs`），每個通告類別有兩種遊戲隨機抽一種（`MiniGameKind::choices`）：打歌（節奏）、搶答（反應）、擺姿勢（記憶）、走位（時機）、簽名會（連打）、記者會（選答，題目在 `minigame::QUESTIONS`）、閃避狗仔（左右閃）、趕場（照路牌按方向）。規則是 `stardom_core::minigame` 的純狀態機（`update(dt)`／`press(key)`，有測試），通告主技能越高判定越寬；分數用 `PerformGig` 記進 `GameState.performances`，通告結算時套用 `minigame::Aftermath`：成功比率 ×(0.7 + 0.6s)、通告技能成長 ×(0.6 + 0.8s)、自信 ±5、壓力 ±3，部分遊戲另有招牌效果（打歌／簽名會加人氣、記者會／閃避狗仔影響風評）；50 分等於沒玩，沒玩的（「交給藝人」或秘書視窗切成「自動判定」，`Preferences.minigames`）完全不變。設計與理由見 `docs/backlog/minigame-polish.md`。按鍵直接從 egui 事件取出（不算按住的自動連發），後面的系統看不到。畫面是全螢幕背景 `sprites/minigames/mg-*.png` 加藝人動作圖 `characters/<slug>-action.png`（3×4 格，順序見 `minigame::Frame`）與配角圖 `minigames/crowd.png`（歌迷、狗仔、記者，2×4 格，見 `Extra`），缺圖時改用程式畫的背景與小人
4. `execute_week()`: 快照狀態 → 逐一發送 GameCommand → AdvanceWeek → 比對前後差異 → 產生 WeekReport。訓練與打工在核心逐日判定（`daily.rs`：每天大成功 ×1.5／成功／失敗 ×0 且壓力 +2，失敗率看壓力與體能、大成功率看自信；`Settings.daily_rolls = false` 時每天都是成功），每位藝人的七天記在 `GameState.last_week`
5. 先播「本週行程」（`ui/week_show.rs`）：每位藝人一格小舞台（活動場景圖 `assets/sprites/events/act-*.png` + 頭像 + 程式特效），星期一到日逐日蓋章、跳數字，Enter 跳過、再按一次換下一位或進結算。預設一位播完換下一位，秘書視窗可切成一次全部（存在 `config/preferences.toml`，`prefs.rs`；這是畫面偏好，不進核心 `Settings` 也不進存檔）
6. 顯示結算報表（卡片逐張出現），按「確定」或 Enter／空白鍵關閉；動畫未播完時按鍵會先跳過動畫
7. 下一週開始：天數重設、奇數週重抽通告看板（`gig_board`：每類最多 3 則，只抽旗下最高知名度等級 +1 級以內的通告）、排入 WeekStart 劇本

破產或三年期滿時排入一則 `Ending` 劇本；期滿時後面再接每位藝人的 `Epilogue` 尾聲，全部播完由 `ui/ending.rs` 顯示結局標題卡。年度大獎每個獎每年一次、只有一位得主，結果放在 `GameState.pending_ceremonies` 給典禮畫面播。存檔三格 `saves/slot{1,2,3}.ron`（秘書視窗存、主選單「繼續遊戲」選格讀），路徑和 `data/` 一樣相對於 cwd。

藝名：簽約時跳出「取藝名」視窗（`panels::stage_name_modal`），`SignArtist { stage_name }` 用 `Artist::take_stage_name` 改名，本名留在 `Artist.real_name`（空字串代表沒取藝名）；名字檢查在 `GameState::stage_name_problem`（最多 6 字、不可空白或重名）。劇本 speaker 照寫本名，對話框用 `GameState::speaker_name` 顯示藝名；立繪與坐姿一律用本名查（`real_name()`／`real_name_of`），藝名由 `widgets::alias_portrait` 對到本名的立繪。

合約：簽約一年（`Settings.contract_weeks`，預設 52 週），到期那週藝人進 `GameState.pending_renewals`，由 `renewal_ui` 跳出續約談判（危機與典禮之後）；藝人要求的抽成見 `recruitment::renewal_demand`（知名度越高、叛逆 ≥ 60 越低，下限 10%），可以照要求續約（`RenewContract { accept_demand: true }`，自信 +3）、堅持原條件（叛逆 +10、壓力 +5）或不續約（`ReleaseArtist`，藝人離開，依索引的 `pending_gigs`／`active_crises` 會跟著位移）。

經濟：通告酬勞由公司依藝人的 `commission_rate` 抽成入帳（`game::company_cut`），打工收入全額入帳；每週扣 `base_weekly_upkeep`（房租）加辦公室等級的維護費。數值依據見 `docs/balance.md`。

### Data Files

```
data/
├── artists/         # ArtistDefinition (sample) + ArtistProspect (recruitable)
├── awards/          # AwardDef (6 awards)
├── crises/          # CrisisDef (8 crises)
├── gigs/            # GigDef (43 gigs, 7–8 per category, every recognition tier)
├── jobs/            # JobDef (8 jobs; optional `scene` for the weekly show)
├── locations/       # LocationDef (7 map locations, services, host)
├── offices/         # OfficeUpgradeDef (3 tiers)
├── outfits/         # OutfitDef (10 outfits)
├── photoshoots/     # PhotoShootDef (5 photo shoots)
├── scripts/         # Vec<ScriptDef> per file (story_*.ron: 6 artist arcs, misc, business locations, endings, epilogues; events_*.ron: random/personal events)
├── training/        # TrainingDef (6 trainings, one per skill)
└── trips/           # TripDef (5 trips)
```

### Brand

- 系列：REDÓSCOVERY（全大寫正式）/ Redóscovery（一般文字）
- 遊戲：REDÓ Stardom
- 程式碼/URL：`redoscovery` / `redo-stardom`（無附加符號）
- ADR-001 記錄完整規範

## Testing

```bash
cargo test --workspace          # 226 tests
cargo test -p stardom-core      # 只跑 core（不必編 Bevy，快很多）
cargo test -p stardom-core daily::           # 跑單一模組
cargo test -p stardom-core contract_runs_out_and_waits_for_renewal  # 跑單一測試
cargo clippy --workspace -- -D warnings
cargo fmt --check --all
cargo run -p redo-stardom       # 啟動遊戲（必須在 repo 根目錄執行）
cargo run -p stardom-editor     # 資料編輯器（同樣在 repo 根目錄執行）
env STARDOM_EDITOR_SHOTS=<dir> cargo run -p stardom-editor  # 編輯器開幾個檔各存一張 .ppm 截圖後結束（用 magick 轉 png）
env REDO_STARDOM_SHOTS=<dir> cargo run -p redo-stardom  # 自動巡覽各畫面並存截圖後結束
env REDO_STARDOM_MINIGAME=all cargo run -p redo-stardom  # 跳過主選單直接反覆玩小遊戲（或 rhythm,press 等 slug；可加 REDO_STARDOM_EASE=0..1、REDO_STARDOM_ARTIST=田中雪），不影響存檔
env REDO_STARDOM_MUTE=1 cargo run -p redo-stardom       # 這次執行關掉音效與音樂（不寫入設定）
cargo run -p stardom-core --example balance --release [局數]  # 三年平衡模擬（策略 × 單人/滿編）
```

- 美術流程：`tools/art/gen.sh <name>...`（codex 生圖，提示詞在 `tools/art/prompts/`）→ `uv run tools/pixelize.py bg|sprite|sheet ...` 轉成像素素材，細節見 `docs/asset-conventions.md`
- 資料檢查在 `stardom-core/src/validate.rs`：解析 `data/**` 下所有 RON 並檢查交叉引用（劇本 speaker 白名單 `SPEAKERS`、節點跳轉、地點 slug、事件圖檔案等），測試和編輯器共用；新增資料檔類型要在 `DataKind::of` 登記，編輯器的 `convert.rs` 也要對應型別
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
| `config/settings.toml` | 可調整的遊戲設定（開新遊戲時讀取，沒寫的欄位用預設值；平衡模擬也讀） |
| `docs/balance.md` | 數值目標、平衡模擬結果與調整紀錄 |
| `docs/playtest.md` | 試玩清單、待決策事項、快速測試與調整方法 |
| `BACKLOG.md` | 待辦清單（roadmap / 隨手記，見下方 Backlog 一節） |

## Known Issues

- Fusion Pixel 12px 繁中覆蓋率 92%，部分罕用字可能缺字；`redo-stardom` 的 `glyphs` 測試會掃 `data/` 與 UI 程式碼裡所有字串，有字型畫不出的字就失敗（目前 0 個），寫劇本遇到時換個說法

## Backlog

待辦落點對齊全域分層規範（見 `~/.claude/CLAUDE.md` 的「Backlog / 待辦備忘」）：

- **L1 — 根目錄 `BACKLOG.md`**：唯一的待辦清單，含 v0.1.1 roadmap 與隨手記。格式 `- [ ] 標題 — 一句說明（YYYY-MM-DD）`，可按主題分區。
- **L2 — `docs/backlog/<slug>.md`**：某項確定要做、需要寫設計或要對應 issue 時，從 `BACKLOG.md` 移出獨立成檔（kebab-case，可加 `status`/`created`/`issue` frontmatter）。目前尚無 L2 項目。
- **備忘 / 踩坑 / 方向**不進 backlog：放專案 memory（`~/.claude/projects/*/memory/`）或本檔的 Known Issues。
