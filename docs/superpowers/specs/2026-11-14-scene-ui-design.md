# 場景式主畫面與城市地圖設計（Scene UI）

- 日期：2026-11-14
- 狀態：實作中（使用者授權直接實作，不需逐步確認）
- 取代：`docs/references/ui-analysis.md` 中「不使用地圖導航」的決定

## 1. 目的

讓遊戲從「數值面板」變成類似《明星志願》1/2 與《美少女夢工場》的場景式遊戲：
玩家坐在經紀人座位上，透過桌上與房間裡的少數物件操作；
透過玻璃窗看到藝人當週的狀態；開車出門到城市地圖，進入各地點以 AVG 方式對話、挖角、接通告、購物、遇到事件。

## 2. 決定事項

| 項目 | 決定 |
|---|---|
| 玩家身分 | 經紀人（v1）。藝人模式之後再做，場景結構可替換 |
| 主畫面 | 經紀人座位視角（desk POV） |
| 解析度 | 像素畫布 512×384，整數 2× 放大到 1024×768 視窗；文字由 egui 以原生解析度繪製 |
| 時間 | 藝人行程以「週」為單位；經紀人的一週有 7 天，出門一次用掉一天 |
| 地圖用途 | 挖角、購物、接通告、地點事件 |
| 藝人上限 | Starter 3 → Standard 4 → Premium 5 → Luxury 6 |
| 美術來源 | codex CLI `image_generation`，再由 `tools/pixelize.py` 縮圖、減色、去背、切格 |

## 3. 主畫面（辦公室）

### 3.1 可點物件（只留必要功能）

| 物件 | 功能 |
|---|---|
| 窗外的藝人（每人一個座位） | 藝人資料卡：屬性、技能、本週行程安排（訓練／打工／休息）、換裝 |
| 桌曆 | 顯示「第 N 年 第 N 週 星期 X」；點擊推進一週 |
| 車鑰匙 | 出門 → 城市地圖（不花天數，進地點才花） |
| 帳簿 | 公司經營：資金、每週支出、三年目標進度、辦公室升級／降級 |
| 秘書 | 訊息紀錄、提示（誰還沒排行程、今天哪裡有人出沒的傳聞） |

只顯示、不可點：白板（每位藝人一列，磁鐵顏色表示本週行程）、獎盃櫃（依已獲獎項顯示獎盃）。
系統選單用 Esc。可點物件只有在滑鼠移上去時才發亮，裝飾物保持低對比。

### 3.2 藝人座位與坐姿

藝人不走動，每人在休息室有固定座位（座位數 = 該辦公室等級的藝人上限）。每位藝人一張 8 格設定圖：

| 坐姿 | 幀數 | 對應狀態 |
|---|---|---|
| idle：看向鏡頭、眨眼 | 2 | 本週尚未安排 |
| read：讀書／劇本、翻頁 | 2 | 訓練 |
| think：托腮想事情 | 2 | 壓力 ≥ 70（優先） |
| sleep：睡覺 zZ | 2 | 休息 |
| （空椅 + 便條） | 0 | 打工、通告外出中 |

### 3.3 秘書

設定圖約 8 格：打字（2，預設循環）、思考（2）、看向玩家微笑（1，只當轉場，停 1–2 秒）、說話（2，訊息框出現時）。
每隔幾秒依權重隨機切換（打字 6 成、思考 3 成），切換時有機率先插一下微笑。

### 3.4 辦公室升級替換的元件

| 元件 | Starter | Standard | Premium | Luxury |
|---|---|---|---|---|
| 房間背景（含窗外休息室、秘書桌、前景辦公桌） | 舊公寓小辦公室 | 一般辦公室 | 木質裝潢 | 高樓層、落地窗 |
| 休息室座位 | 3 | 4 | 5 | 6 |
| 車鑰匙 | 機車 | 小車 | 轎車 | 名車 |

桌曆、帳簿、秘書、白板磁鐵、獎盃不隨等級替換。每個等級的座位位置、物件點擊範圍寫在 `assets/scenes/office.ron`，換圖不改程式。

## 4. 城市地圖與地點

地圖是一張 512×384 背景加熱區（`assets/scenes/map.ron`）。滑鼠移到地點上顯示名稱與今日狀態：有人出沒（剪影）、有新通告（$）。
點地點 → `VisitLocation`（用掉一天）→ 進入地點場景；「回辦公室」不花天數。

| 地點 | slug | 服務 |
|---|---|---|
| 電視台 | `tv-station` | 通告：影視、綜藝 |
| 唱片公司 | `record-company` | 通告：音樂、創作 |
| 廣告公司 | `ad-agency` | 通告：代言、模特 |
| 服飾店 | `boutique` | 購買服裝 |
| 咖啡廳 | `cafe` | 挖角、事件 |
| 舞廳 | `disco` | 挖角、事件 |
| 圖書館 | `library` | 挖角、事件 |

### 4.1 地點場景（AVG）

- 地點背景全畫面；有人物時中央顯示立繪
- 下方對話框（說話人名牌 + 逐字顯示），點擊或 Enter 前進，有選項時顯示選單
- 進場先播符合條件的劇本；沒有劇本時由地點負責人說招呼語（`LocationDef.greeting`）
- 劇本結束後顯示地點選單：接通告／購物／邀請加入（當天有候選人時）／離開

### 4.2 通告看板（修正已知問題）

`GameState.gig_board` 為目前檔期的通告。新遊戲開始與每兩週（奇數週）重新抽選：每個類別從目錄隨機取至多 2 筆。
在地點接下通告 = 指派一位藝人（寫入 `WeekPlan`，週結算時送出 `AssignGig`），該通告從看板移除。

## 5. Core API 變更（stardom-core）

```rust
// calendar.rs
pub struct Calendar { /* ...既有欄位... */ #[serde(default = "one")] pub day: u32 } // 1..=7 今天；8 = 本週已無外出
fn advance_day(&mut self); // advance_week() 時 day 重設為 1
fn days_left(&self) -> u32; // 8 - day

// location.rs（新）
pub struct LocationId(pub u32);         // id_newtype!
pub enum LocationService { Gigs(Vec<GigCategory>), Shop, Scout }
pub struct LocationDef { id, slug: String, name: String, services: Vec<LocationService>,
                         host: Option<String>, greeting: String }

// game.rs
GameCommand::VisitLocation { location: LocationId } // day<=7 才有效；設定 current_visit、排入劇本、day += 1
GameCommand::LeaveLocation
GameCommand::ChooseDialogue { script_id: ScriptId, node_id: u32, choice: usize } // 套用選項效果
GameCommand::FinishScript { script_id: ScriptId } // 移出佇列、記為已看過
GameState { location_catalog, current_visit: Option<LocationId>, gig_board: Vec<GigId>,
            script_queue: Vec<ScriptId>, seen_scripts: Vec<ScriptId> }
fn present_prospects(&self) -> Vec<usize>;   // 目前地點、今天出沒的候選人 index
fn gigs_at(&self, location) -> Vec<&GigDef>; // 看板上屬於該地點類別的通告
fn queue_week_start_scripts(&mut self);      // 新遊戲與 AdvanceWeek 後呼叫

// narrative.rs
enum ScriptTrigger { MonthReached, WeekReached, Manual, Visit(LocationId), WeekStart }
enum ScriptCondition { MinWeek(u32), ArtistSigned(ArtistId), ArtistNotSigned(ArtistId),
    ProspectPresent(ArtistId), PopularityAtLeast(ArtistId, i32), StressAtLeast(ArtistId, i32),
    WeeksSinceSigned(ArtistId, u32), Seen(ScriptId), Chance(u32) }
ScriptDef { ..., #[serde(default)] conditions, #[serde(default)] subject: Option<ArtistId>,
            #[serde(default)] repeatable: bool, #[serde(default)] priority: i32 }
ScriptEffect 新增 ChangeImage(ImageTag, i32)；效果套用到 subject 藝人（AddMoney 套用公司）

// artist.rs
Artist { #[serde(default)] signed_week: u32 } // SignArtist 時設為 total_weeks_elapsed
```

- 藝人上限調整：`data/offices/default_offices.ron` 的 `max_artists_bonus` 改為 1 / 2 / 3（起始 3）
- 候選人的 `location` 改為地點 slug（`cafe`、`disco`、`library`）
- 開場：起始藝人林夢華（ArtistId 1）

## 6. 劇情內容（第一版）

| 角色 | 地點／星期 | 章節 |
|---|---|---|
| 秘書 周曉雯 | 辦公室 | 開場介紹（第 1 週） |
| 林夢華（起始藝人） | 辦公室 | 1. 開場：第一天報到；2. 第 4 週後：對未來的不安（選擇影響壓力／形象）；3. 人氣 ≥ 30：第一次被認出來 |
| 田中雪 | 咖啡廳，週三 | 1. 初遇：在角落彈吉他；2. 簽約 3 週後：想寫自己的歌；3. 人氣 ≥ 25：第一次登台的緊張 |
| 林美琳 | 圖書館，週二 | 1. 初遇：讀劇本的女孩；2. 簽約 3 週後：想演戲的理由；3. 壓力 ≥ 60：深夜的自我懷疑 |
| 陳瑞克 | 舞廳，週五 | 1. 初遇：舞池中央的男人；2. 簽約 3 週後：那張三萬塊的收據（對合約的不信任）；3. 人氣 ≥ 25：綜藝節目要他穿蓬蓬裙跳舞 |

另有 3 則地點隨機事件（咖啡廳、舞廳、圖書館各一，`Chance`），以及各地點負責人的招呼語：
電視台「王製作」、唱片公司「張企劃」、廣告公司「莉莎總監」、服飾店「阿May 店長」。

### 結局

破產（`GameOver`）或三年目標期間結束（`PostEnding`）時，排入一則 `Ending` 劇本：條件成立的劇本中 priority 最高的那則。播完顯示結局標題卡，目標期間結束可以選擇繼續經營，破產只能回標題。

| ID | 結局 | 條件 | Priority |
|---|---|---|---|
| 500 | 熄燈 | `Bankrupt` | 100 |
| 503 | 三冠之夜 | `AwardsAtLeast(3)` | 90 |
| 502 | 第一座獎盃 | `AwardsAtLeast(1)` | 50 |
| 501 | 還在路上 | （無） | 0 |

目標期間結束（不含破產）時，結局之後接著播每位旗下藝人的尾聲（`Epilogue` 劇本，`subject` 是該藝人）：每人取條件成立中 priority 最高的一則，依序是得過獎（`AwardWonBy`，20）、知名度 ≥ 2000（`RecognitionAtLeast`，10）、一般（0）。尾聲全部播完才顯示結局標題卡。劇本在 `data/scripts/story_epilogues.ron`（ID 610–642）。

### 年度大獎

每個獎每年在頒獎月份舉辦一次（`ceremonies_held` 記錄年份）。入圍條件是做過該類別的通告；我方入圍者中分數最高的人，分數超過 AI 對手（`ai_competitor_score`、`rival_name`）就得獎，每個獎只有一位得主。結果放進 `pending_ceremonies`，週結算關閉後顯示頒獎典禮畫面（`ui/ceremony.rs`：舞台、入圍名單、「得獎的是……」、揭曉），按一下或 Enter 關閉；危機事件等典禮結束才出現。

### 存檔

三格存檔 `saves/slot{1,2,3}.ron`。秘書視窗的「存檔 1／2／3」按鈕寫入（滑鼠停在按鈕上會顯示該格內容），主選單「繼續遊戲」打開存檔選單，列出每格的年週、資金與藝人數；訓練與打工的資料重新從 `data/` 讀。

## 7. 美術素材清單

位置依 `docs/asset-conventions.md`；尺寸皆為 512×384 畫布上的像素。

| 類別 | 檔案 | 數量 |
|---|---|---|
| 辦公室背景 | `backgrounds/office-{starter,standard,premium,luxury}.png` | 4 |
| 地圖 | `backgrounds/city-map.png` | 1 |
| 地點背景 | `backgrounds/location-<slug>.png` | 7 |
| 桌面道具 | `ui/prop-calendar.png`、`ui/prop-ledger.png`、`ui/prop-keys-<tier>.png` | 6 |
| 秘書 | `characters/secretary-sheet.png` | 1 |
| 藝人坐姿 | `characters/<slug>-seated.png`（4 列 × 2 格） | 4 |
| 立繪 | `characters/<slug>-portrait.png` | 9 |

角色 slug：`lin-menghua`、`tanaka-yuki`、`lin-meilin`、`chen-ruike`、`secretary`、`host-tv`、`host-record`、`host-ad`、`host-boutique`。

## 8. 不做的事

- 藝人走路、轉身動畫；鏡子
- 服裝反映在 Q 版上（服裝只影響數值與資料卡的程序化頭像）
- 週結算小劇場的動作動畫（維持現有結算卡片）
- 藝人模式

## 9. 實作清單

- [x] core：Calendar.day、LocationDef、VisitLocation／LeaveLocation、gig_board 輪替
- [x] core：劇本觸發與條件、ChooseDialogue／FinishScript、signed_week、效果套用 subject
- [x] data：地點、通告擴充、候選人 slug、辦公室上限、劇本
- [x] tools/pixelize.py：背景、設定圖切格對齊、立繪去背
- [x] 美術：辦公室 ×4、地圖、地點 ×7、道具、秘書、坐姿 ×4、立繪 ×9
- [x] app：512×384 像素畫布與 2× 相機、場景切換（辦公室／地圖／地點）
- [x] app：辦公室場景（熱區、座位動畫、秘書狀態機、白板、獎盃、桌曆文字）
- [x] app：藝人資料卡、帳簿、秘書紀錄（egui 視窗，沿用 theme/widgets）
- [x] app：地圖熱區與狀態、地點 AVG 場景（立繪、對話框、選單）、接通告／購物／挖角
- [x] app：舊面板（hud／dashboard／central_tabs／game_log）退場，週結算與危機沿用
- [x] dev_capture 巡覽更新、`docs/screenshots/03-scene-ui/`
- [x] 文件：CLAUDE.md、architecture.md、asset-conventions.md（解析度）、ui-analysis.md 註記、README 狀態
- [x] 結局（Ending 劇本 + 標題卡）、單格存讀檔
- [x] 陳瑞克簽約後劇情、藝人個別尾聲、三格存檔、年度大獎典禮
