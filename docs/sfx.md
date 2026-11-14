# 音效清單

遊戲目前有 9 種音效，都在 `assets/audio/se/`。現在的檔案是 `tools/sfx.py` 用方波和三角波合成的暫代音，可以直接換成素材庫裡的音效。程式在 `crates/redo-stardom/src/audio.rs`。

## 替換方式

1. 找到要換的音效，轉成同名的 `.ogg`（指令見下方）。
2. 覆蓋 `assets/audio/se/` 裡的同名檔案。
3. 重開遊戲。

注意事項：

- **檔名不能改**，程式只認下表的 9 個名字。`cargo test` 會檢查 9 個檔案都存在。
- **換過之後不要再跑 `uv run tools/sfx.py`**，它會把 9 個檔案全部覆蓋回合成音。
- 測試時想安靜，用 `env REDO_STARDOM_MUTE=1 cargo run -p redo-stardom`；試聽音效時則不要加。

## 曲目

| 檔名 | 什麼時候播 | 現在的長度 | 建議 |
|---|---|---|---|
| `click.ogg` | 按下任何按鈕或選單格（最常聽到） | 0.05 秒 | 很短、很輕的「喀」。會一直聽到，寧可小聲也不要搶耳 |
| `blip.ogg` | 對話往下一句；小遊戲每一次按對（節奏的每個音、連打的每一下） | 0.04 秒 | 極短的「嗶」或打字聲。小遊戲連打時會密集播放，不能有長尾音 |
| `confirm.ogg` | 對話中選了一個選項 | 0.16 秒 | 比 click 明確的確定音，稍微上揚 |
| `stamp.ogg` | 本週行程每一天蓋章（普通成功）；一次全部播放時每天都用這個 | 0.09 秒 | 蓋印章的「咚」，乾脆 |
| `great.ogg` | 本週行程的大成功、通告成功；小遊戲 50 分以上 | 0.24 秒 | 短的上行琶音或「叮」，開心的 |
| `fail.ogg` | 本週行程的失敗、通告失敗；小遊戲未滿 50 分；頒獎典禮沒得獎 | 0.28 秒 | 短的下行音，失望但不刺耳（會常聽到） |
| `cash.ogg` | 週結算出現收入時 | 0.27 秒 | 收銀機或硬幣聲 |
| `alarm.ogg` | 危機事件跳出時 | 0.48 秒 | 警示音，緊張但不要嚇人 |
| `fanfare.ogg` | 頒獎典禮揭曉得獎者 | 1.55 秒 | 短號曲或喇叭齊奏，可以到 2–3 秒 |

長度只是參考，素材比較長也能用；但 `click`、`blip`、`stamp` 會頻繁播放，最好在 0.2 秒以內。

## 規格

- 格式：Ogg Vorbis（`.ogg`），單聲道或立體聲都可以，取樣率 44.1 kHz 或 22.05 kHz。
- 音量：遊戲以原音量播放音效（背景音樂是一半音量）。建議 9 個檔案音量大致一致，以 `click` 為最小聲。
- 開頭不要留空白，按下去就要響。

## 轉檔指令

```bash
# 有 libvorbis 的 ffmpeg
ffmpeg -i input.wav -af "silenceremove=start_periods=1:start_threshold=-50dB,loudnorm=I=-18" -ar 44100 -c:a libvorbis -q:a 5 assets/audio/se/click.ogg
# 沒有 libvorbis 時（Homebrew 預設的 ffmpeg 可能沒有）改用內建編碼器
ffmpeg -i input.wav -af "silenceremove=start_periods=1:start_threshold=-50dB,loudnorm=I=-18" -ar 44100 -ac 2 -c:a vorbis -strict -2 assets/audio/se/click.ogg
```

`silenceremove` 剪掉開頭的空白，`loudnorm` 把音量拉到差不多。很短的音效 `loudnorm` 有時會不準，聽起來太大或太小就拿掉它，改用 `-af volume=0.5` 之類手動調。

## 要加新音效時

目前每種聲音共用在好幾個地方（例如 `great` 同時是大成功和小遊戲高分）。如果素材庫有更合適的聲音，想把某個地方分出來用不同的音效，記在 `docs/playtest.md` 的回饋紀錄，之後再加新的種類（要改 `audio.rs` 的 `Sfx` 和呼叫的地方）。
