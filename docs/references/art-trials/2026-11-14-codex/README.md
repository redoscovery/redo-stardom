# 美術試作：codex 生圖（2026-11-14）

用 codex CLI 內建的 image_generation 生成，再縮圖與減色成真正的像素圖。

| 檔案 | 內容 |
|---|---|
| `office-starter.png` | 第一版辦公室（偏暗、寫實，被否決：演藝圈要明亮多彩） |
| `office-bright.png` / `office-bright-640.png` | 明亮版辦公室，原圖與 640×360、48 色 |
| `city-map.png` / `city-map-640.png` | 城市地圖：電視台、片廠、唱片公司、廣告公司、咖啡廳、舞廳、圖書館、服飾店、經紀公司 |
| `chibi-sheet.png` / `chibi-strip-64.png` | Q 版角色 14 格（待機、正面走、側面走、揮手、驚訝、疲累），切格後 64px 高、24 色共用色盤 |
| `walk-right.gif` | 側面走路 4 格循環 |
| `mock-office.png` | 辦公室 + 3 個 Q 版的合成示意（2× 放大） |

處理方式：背景 `magick -filter Box -resize 640x360! +dither -colors 48`；角色先去掉洋紅背景、以連通區域切格、BOX 縮放後統一量化。

## 第二輪（回饋：辦公室太粉、走路不順、Q 版和場景不搭）

| 檔案 | 內容 |
|---|---|
| `office-v3.png` / `office-v3-640.png` | 木色 + 米白為底、點綴色分散的辦公室 |
| `chibi-v3.png` / `chibi-v3-strip.png` | 以 `office-v3.png` 當風格參考圖（`codex exec --image`）生成的 Q 版，2×6 格：待機、眨眼、揮手×2、驚訝、疲累、側走 6 格 |
| `mock-office-v3.png` | 辦公室 + Q 版合成（約 100px 高、腳下陰影、套用背景色盤） |
| `walk-office-v3.gif` / `walk-inplace-v3.gif` | 走過辦公室、原地走路 |

改善做法：
- 人物用背景當參考圖生成，輪廓粗細與色調一致；縮放後再映射到背景的色盤
- 依固定格切圖，以「頭部重心 x + 腳底」對齊，消除抖動；走路改 6 格
- 人物放大到約桌高加一個頭（640×360 下約 100px），加腳下陰影

## 第三輪：主畫面佈局概念（回饋：從門口看向座位、藝人在空地走動很怪）

| 檔案 | 佈局 |
|---|---|
| `layout-desk-pov.png` | 經紀人座位視角：前景桌面道具當按鈕、左側秘書、右側獎盃櫃／白板／資料櫃，中央玻璃窗看出去是練習室 |
| `layout-cutaway.png` | 公司剖面（娃娃屋式）：練習室、休息室、經紀人辦公室、會議室同時可見 |
| `layout-lounge.png` | 會議室／休息室正面：藝人圍坐長桌，秘書從門口探頭 |
