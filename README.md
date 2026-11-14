# REDÓ Stardom

以經典 DOS 遊戲《明星志願》系列為靈感的明星經紀模擬遊戲，舞台是 1990 年代初的台北演藝圈。

本專案為 [REDÓSCOVERY](https://github.com/redoscovery) 系列作品之一。

## 遊戲概念

玩家扮演演藝經紀公司的經紀人，三年內發掘、培養旗下藝人，目標是讓他們登上巔峰、拿下年度大獎。

- **辦公室**：替每位藝人排一週的訓練、打工或通告，點桌曆推進一週
- **城市地圖**：開車到電視台、唱片公司、咖啡廳等地點接通告、買服裝、遇見新藝人，每去一處用掉一天
- **通告小遊戲**：通告結束時親自上場玩一場約 10 秒的小遊戲（打歌、搶答、記者會等八種），成績影響通告評價與藝人狀態；也可以交給藝人自動判定
- **劇情與事件**：六位可簽約藝人各有劇情線與尾聲，另有隨機事件、危機、合約續約談判
- **年度大獎與結局**：每年一次頒獎典禮，三年期滿依成績進入不同結局
- 遊戲內容全部由 `data/` 下的資料檔定義，附資料編輯器

## 狀態

🚧 可玩原型（v0.1.1），目前在試玩測試階段。部分美術仍是程式畫的暫代版本，背景音樂還沒有曲子。

## 開始玩

需要 Rust 1.94 以上。字型檔不在版控內，第一次編譯前請照 [`assets/fonts/README.md`](assets/fonts/README.md) 放好。

在 Finder 雙擊 `play.command`，或在終端機：

```bash
cargo run --release -p redo-stardom   # 在 repo 根目錄執行
```

遊戲從啟動時所在的資料夾讀 `data/`、`assets/`、`config/`、`saves/`，所以一定要在 repo 根目錄啟動（`play.command` 會自己切過去）。第一次編譯要幾分鐘，之後幾秒就能開。

- 滑鼠點選操作；Enter 或空白鍵跳過動畫、關閉結算
- 小遊戲用方向鍵與空白鍵
- 存檔有三格，在辦公室點秘書存檔，主選單「繼續遊戲」讀取
- 秘書視窗可以開關音效、音樂、小遊戲，以及切換本週行程的播放方式

## 試玩測試要看的文件

目前在試玩階段，請依序看：

1. [`docs/playtest.md`](docs/playtest.md)：**試玩清單**（要玩、要檢查的項目）、**要決定的事**、快速測試與調整的方法，最後有回饋紀錄區
2. [`docs/sfx.md`](docs/sfx.md)：**音效清單**，9 種音效各在哪裡播放、怎麼換成自己的素材
3. [`docs/bgm.md`](docs/bgm.md)：**背景音樂清單**，每個畫面要什麼曲子、怎麼放進遊戲

## 測試與調整

```bash
env REDO_STARDOM_MINIGAME=all cargo run -p redo-stardom  # 直接反覆玩小遊戲（或 rhythm,press 等代號）
env REDO_STARDOM_MUTE=1 cargo run -p redo-stardom       # 這次執行不出聲
cargo run -p stardom-editor                              # 資料編輯器（藝人、通告、劇本等）
cargo test --workspace
```

開新遊戲時的數值（起始資金、年限、藝人上限等）在 `config/settings.toml`。完整的試玩清單與調整方法見 [`docs/playtest.md`](docs/playtest.md)。

## 文件

- [`docs/playtest.md`](docs/playtest.md)：試玩清單、快速測試與調整方法
- [`docs/architecture.md`](docs/architecture.md)：架構總覽
- [`docs/balance.md`](docs/balance.md)：數值目標與平衡模擬
- [`docs/sfx.md`](docs/sfx.md)：音效清單與替換方式
- [`docs/bgm.md`](docs/bgm.md)：背景音樂曲目清單
- [`docs/superpowers/specs/`](docs/superpowers/specs/)：設計規格
- [`docs/screenshots/`](docs/screenshots/)：畫面演進

## 聲明

本專案不使用原作的美術素材與遊戲內容，旨在以全新原創的方式復刻當年的遊戲體驗。
