# Taiwan Bike Info — Live bikes and docks near you

> **Pain point:** Riders arrive at empty docks. This shows live public-bike availability, fares and nearby stations — keyless for Taipei/New Taipei/Taoyuan.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-bike-info && cd taiwan-bike-info && cargo run --release → http://127.0.0.1:8922`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣公共自行車使用平台（taiwan-bike-info）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-bike-info)](https://github.com/thorughbred78ai-svg/taiwan-bike-info/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Taiwan Open Data](https://img.shields.io/badge/Taiwan-Open%20Data-1e8449)](https://github.com/thorughbred78ai-svg/taiwan-bike-info)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-bike-info.git && cd taiwan-bike-info && cargo run --release`，然後開啟 <http://127.0.0.1:8922>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-bike-info/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。無 header logo、無內建金鑰、無個人資料。

> **非官方發布。** 可借車輛與可還空位以營運單位即時資料為準；費用為估算（不含市民卡／TPASS／轉乘優惠與跨區調度費），實際以營運單位公告與扣款為準。程式／AI 輸出須經專業判斷，不得作為行政處分之唯一依據。

Rust axum 單一服務（綁 `127.0.0.1:8922`、前端內嵌、mimalloc、systemd socket activation＋600 秒閒置退出），提供全台公共自行車 GIS 圖台（站點位置、即時可借車輛數／一般車／電輔車、可還空位、總格、營運狀態）、站名／地址搜尋、地址或地標查詢鄰近站點（含距離與步行估算、地圖點選、瀏覽器定位）、各縣市費用與會員加入方式、費用估算器，以及 22 縣市目錄。免金鑰即時串接臺北、新北、桃園開放資料；其餘有公共自行車縣市經交通部 TDX（使用者自填金鑰、不儲存）；無系統縣市誠實標示並附官方連結。

## 資料來源（2026-12-25 實測）

| 來源 | 上游 | 金鑰／登入 | 實測結果 | 本服務 API |
|---|---|---|---|---|
| 臺北市 YouBike2.0 即時資訊（臺北市資料大平臺） | `tcgbusfs.blob.core.windows.net/dotapp/youbike/v2/youbike_immediate.json` | 免 | 200：1,836 站，含可借／可還／總格／座標／地址；**無電輔車明細**（顯示「上游無明細」，不假造） | `city=TaipeiOpen`（預設） |
| 新北市 YouBike2.0 即時資訊（新北市資料開放平臺） | `data.ntpc.gov.tw/api/datasets/010E5B15-.../json?page=0&size=5000` | 免 | 200：1,644 站，含 `yb2_quantity`／`eyb_quantity` 電輔明細 | `city=NewTaipeiOpen` |
| 桃園 YouBike2.0 即時資訊（桃園資料開放平台） | `opendata.tycg.gov.tw/api/v1/dataset.api_access?rid=08274d61-...&format=json&limit=2000` | 免 | 200：767 站，`sbi_detail` 含 yb2／eyb 明細；不帶 `limit` 只回 20 站 | `city=TaoyuanOpen` |
| 臺中市公共自行車開放資料（舊資源） | `newdatacenter.taichung.gov.tw` resource download | 免 | 2026-12-25 舊 resource id 回 `success=false` 無資料，故臺中改走 TDX 金鑰路徑，如實標示 | `city=Taichung`（TDX） |
| 交通部 TDX 公共自行車 Station＋Availability | `tdx.transportdata.tw/api/basic/v2/Bike/...` | 使用者自填 Client Id/Secret；訪客配額極低 | 2026-12-25 訪客模式回 HTTP 429（配額用盡），本平台如實顯示不假造；金鑰路徑依 TDX Bike API 實作，涵蓋 16 個有公共自行車縣市 | `city=Taipei`…`TaitungCounty` |
| OpenStreetMap Nominatim | `nominatim.openstreetmap.org` | 免 | 地標／站名可定位（如台北101）；門牌地址常查無結果 | `GET /api/geocode`、`GET /api/nearby-address` |

未公開文件化的 YouBike 官網地圖統一 feed 本平台**不串接**；只用官方開放資料與 TDX。TDX 金鑰處理：使用者在頁面自填（只保存在頁面記憶體），經本機服務以 OAuth client_credentials 換 token（token 只快取於記憶體），不儲存、不記錄、不傳往 TDX 以外任何地方；亦可改用環境變數 `TDX_CLIENT_ID`／`TDX_CLIENT_SECRET`。申請金鑰：<https://tdx.transportdata.tw/>。即時資料快取 60 秒；上游失敗保留舊資料並標 `stale`／`error`，不把失敗講成無車。

## 功能

- **GIS 圖台**：OSM／國土測繪中心底圖切換；站點依可借／可還狀態著色（綠／橘／紅／灰），點站看可借、電輔、可還與更新時間；點地圖查附近站點。
- **即時查詢**：站名／地址關鍵字（台／臺正規化）、行政區、有車可借／有位可還／有電輔車篩選；每 60 秒自動更新可選；GeoJSON／CSV 匯出。
- **地址查鄰近站點**：輸入地址、地標或站名（或瀏覽器定位／地圖點選）＋半徑，列鄰近站點距離、步行估算（直線距離×1.2÷80m/min）與即時可借／可還。
- **費用與會員**：逐縣市費率、補助、會員加入方式（YouBike App／官網註冊、綁卡、單次租車預授權、傷害險；MOOVO App／官網註冊與綁卡）與官方連結；費用估算器依借車縣市、分鐘、車種估算實付（估算方法見下）。
- **22 縣市目錄**：有系統 16 縣市（YouBike 13：臺北、新北、桃園、新竹市、新竹縣、苗栗、臺中、嘉義縣、嘉義市、臺南、高雄、屏東、臺東；MOOVO 3：彰化、雲林、花蓮）逐一標示免金鑰即時／需 TDX 金鑰／官方網站；基隆、南投、宜蘭、澎湖、金門、連江目前無公共自行車系統，誠實標示並附縣市政府官方連結。
- **雙語介面**：繁體中文／English（英文介面無中文殘留，站名／地址用上游英文欄位）。
- **PWA 離線與推播（v1.2.0）**：可安裝、離線快取與 Web Push 訂閱框架，見下方專節。

## 費用估算方法（誠實標示）

未滿 30 分鐘以 30 分鐘計。YouBike 2.0 前 4 小時每 30 分鐘 10 元、4–8 小時 20 元、8 小時後 40 元（臺東 12／24／48）；2.0E 前 2 小時每 30 分鐘 20 元、之後 40 元（臺東 25／50）。MOOVO 智慧車每 30 分鐘 10 元、電輔 20 元固定費率。補助採借車縣市一般會員前段補助（如臺北／新北 2.0 前 30 分鐘免費、桃園前 60 分鐘免費、彰化前 30 分鐘補助 5 元、雲林補助 10 元），不含市民卡、TPASS、轉乘優惠、單次租車差異與跨區調度費；實際以營運單位公告與扣款為準。

## 限制

- 免金鑰即時僅臺北、新北、桃園三市開放資料；臺北 feed 無電輔明細。其餘 13 個有系統縣市在本平台需使用者自填 TDX 金鑰（訪客配額極低，僅供試看），或用目錄中的官方網站／App。
- MOOVO 為無樁系統，TDX 可還空位可能無資料，顯示「—」不假造；花蓮補助依縣府／MOOVO 公告，估算不含。
- 門牌地址定位受 OpenStreetMap 資料完整度限制；查無時請用地標、站名或地圖點選。
- 費率與補助由各縣市政府與營運單位決定，可能調整；本平台整理自官方公開說明（2026-12-25 查核）。
- 本平台為本機服務（127.0.0.1），未含帳號與雲端同步；不提供租借、付款或會員登入功能。

## Telegram Bot 範例

[telegram/](telegram/) 附 Python 標準函式庫（零相依）Telegram Bot 範例：以指令查詢本機 API（`/stations`、`/nearby`、`/address`、`/fare`、`/directory` 等），並支援訂閱某站可借車輛／可還空位低於門檻時推播（`/subscribe`、`/subscriptions`、`/unsubscribe`）。Token 只經環境變數 `TELEGRAM_BOT_TOKEN` 注入、不入 repo，並以 `TELEGRAM_ALLOWED_CHAT_IDS` 白名單限制；附免 token 的 mock／dry-run 測試。詳見 [telegram/README.md](telegram/README.md)。

## 開發

```bash
cargo test            # 7 個單元測試（目錄、解析、TDX 合併、費率、距離、PWA/推播驗證）
cargo build --release
PORT=8922 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-bike-info
# systemd socket activation 範例見 systemd/
```

文件：[docs/API.md](docs/API.md)、[SKILL.md](SKILL.md)、[mcp/README.md](mcp/README.md)、[examples/](examples/)、[telegram/README.md](telegram/README.md)。

## 涵蓋範圍表（22 縣市，2026-12-25 實測）

| 縣市 | 系統 | 本平台 | 官方連結 |
|---|---|---|---|
| 臺北市 | YouBike 2.0/2.0E | 免金鑰即時（`TaipeiOpen`，實測 1,836 站） | [YouBike](https://www.youbike.com.tw/) |
| 新北市 | YouBike 2.0/2.0E | 免金鑰即時（`NewTaipeiOpen`，實測 1,644 站） | [YouBike](https://www.youbike.com.tw/) |
| 桃園 | YouBike 2.0/2.0E | 免金鑰即時（`TaoyuanOpen`，實測 767 站） | [YouBike](https://www.youbike.com.tw/) |
| 臺中市 | YouBike 2.0/2.0E | 需 TDX 金鑰（開放資料舊資源實測無資料） | [YouBike](https://www.youbike.com.tw/) |
| 臺南市 | YouBike 2.0/2.0E | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 高雄市 | YouBike 2.0/2.0E | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 基隆市 | 無（評估/計畫中） | 官方網站 | [基隆市政府](https://www.klcg.gov.tw/) |
| 新竹市 | YouBike 2.0/2.0E（含竹科） | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 新竹縣 | YouBike 2.0/2.0E | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 苗栗縣 | YouBike 2.0/2.0E | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 彰化縣 | MOOVO | 需 TDX 金鑰 | [MOOVO](https://www.ridemoovo.com/) |
| 南投縣 | 無（評估/計畫中） | 官方網站 | [南投縣政府](https://www.nantou.gov.tw/) |
| 雲林縣 | MOOVO | 需 TDX 金鑰 | [MOOVO](https://www.ridemoovo.com/) |
| 嘉義縣 | YouBike 2.0/2.0E | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 嘉義市 | YouBike 2.0/2.0E | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 屏東縣 | YouBike 2.0/2.0E | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 宜蘭縣 | 無（評估/計畫中） | 官方網站 | [宜蘭縣政府](https://www.e-land.gov.tw/) |
| 花蓮縣 | MOOVO | 需 TDX 金鑰 | [MOOVO](https://www.ridemoovo.com/) |
| 臺東縣 | YouBike 2.0/2.0E（臺東費率） | 需 TDX 金鑰 | [YouBike](https://www.youbike.com.tw/) |
| 澎湖縣 | 無固定系統 | 官方網站 | [澎湖縣政府](https://www.penghu.gov.tw/) |
| 金門縣 | 無（K-Bike 已停止） | 官方網站 | [金門縣政府](https://www.kinmen.gov.tw/) |
| 連江縣 | 無 | 官方網站 | [連江縣政府](https://www.matsu.gov.tw/) |

---

## English

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-bike-info)](https://github.com/thorughbred78ai-svg/taiwan-bike-info/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-bike-info.git && cd taiwan-bike-info && cargo run --release`, then open <http://127.0.0.1:8922>. A prebuilt Linux x86_64 binary is on [Releases](https://github.com/thorughbred78ai-svg/taiwan-bike-info/releases).

Creator: HHHuang. License: MIT OR Apache-2.0. No header logo, no bundled keys, no personal data.

> **Unofficial.** Bike/dock availability follows operator realtime data. Fares are estimates excluding citizen-card/TPASS/transfer discounts and cross-area dispatch fees; operator announcements and actual charges prevail.

A single Rust axum service (binds `127.0.0.1:8922`, embedded frontend, mimalloc, systemd socket activation with 600-second idle exit) providing a Taiwan-wide public bike GIS map (station locations, live bikes to rent incl. general/e-bike detail, docks to return, capacity, service status), station/address search, nearby stations by address or landmark (distance and walk estimate, map click, browser geolocation), per-county fares and how to join, a fare estimator, and a 22-county directory. Keyless realtime integration covers Taipei, New Taipei and Taoyuan open data; other bike counties go through MOTC TDX with a user-supplied key (never stored); counties without a system are labelled honestly with official links.

### Data sources (verified 2026-12-25)

- **Taipei YouBike 2.0 realtime** (Taipei open data, no key): HTTP 200, 1,836 stations; no e-bike detail field, shown as no upstream detail rather than fabricated. `city=TaipeiOpen` (default).
- **New Taipei YouBike 2.0 realtime** (New Taipei open data, no key): HTTP 200, 1,644 stations with general/e-bike detail. `city=NewTaipeiOpen`.
- **Taoyuan YouBike 2.0 realtime** (Taoyuan open data, no key): HTTP 200, 767 stations with `limit=2000`, e-bike detail included. `city=TaoyuanOpen`.
- **Taichung open data**: the legacy resource returned `success=false` with no data on 2026-12-25, so Taichung uses the TDX key path here.
- **MOTC TDX Bike Station + Availability** (16 bike counties): user-supplied Client Id/Secret exchanged locally for a token cached in memory only, never stored or logged. Guest mode returned HTTP 429 on 2026-12-25 (quota exhausted) and is reported honestly. Apply at <https://tdx.transportdata.tw/>.
- **OpenStreetMap Nominatim** for address geocoding; house numbers often return nothing.

The undocumented YouBike website map feed is **not** integrated; only official open data and TDX are used. Realtime data is cached 60 seconds; upstream failures keep stale data flagged with `stale`/`error`.

### Features and limits

GIS map with OSM/NLSC basemaps and availability-colored stations; keyword/district/bikes/docks/e-bike filters; optional 60-second auto-refresh; GeoJSON/CSV export; nearby-by-address with walk estimates; per-county fares, subsidies, membership steps (YouBike app/website registration, card binding, single-rental pre-authorization, injury insurance; MOOVO app/website registration) and official links; fare estimator by county, minutes and bike type. The directory covers all 22 counties: 16 with systems (YouBike 13, MOOVO Changhua/Yunlin/Hualien) and 6 without (Keelung, Nantou, Yilan, Penghu, Kinmen, Lienchiang), labelled honestly. MOOVO is dockless, so TDX return-dock counts may be absent and are shown as "-". Fares/subsidies are set by counties and operators and may change (checked 2026-12-25). Local service only (127.0.0.1); no rental, payment or member login.

See [docs/API.md](docs/API.md), [SKILL.md](SKILL.md), [mcp/README.md](mcp/README.md), [examples/](examples/) and [telegram/README.md](telegram/README.md). Run `cargo test` (7 unit tests) and `cargo build --release`; systemd socket-activation examples are in `systemd/`.

## PWA 離線與推播 / PWA offline & push (v1.2.0)

- 繁體中文：可安裝 PWA（`manifest.webmanifest` 雙語名稱、原創 PNG icons，
  無外部 logo）。Service worker 預快取 app shell（首頁、離線頁、manifest、
  icons），同源 API GET 採 stale-while-revalidate；離線時顯示離線提示，
  快取的可借／可還數量可能不是最新，「無法判讀」不代表有車可借。地圖
  圖磚與 CDN 為跨源、僅走網路，離線地圖可能空白。安裝：瀏覽器選單
  「安裝應用程式／加入主畫面」，或頁面出現安裝按鈕時點選。Web Push 為
  訂閱框架：`VAPID_PUBLIC_KEY` 未設定時狀態為 `cannot_judge`／未啟用、
  訂閱被拒，絕不假造推播成功；設定後訂閱僅儲存於本機
  `data/push_subscriptions.json`（600、gitignore），本服務不讀私鑰、
  不主動外送任何通知。PWA 需 HTTPS 或 localhost 等安全內容環境。
  環境變數另有 `VAPID_PUBLIC_KEY`（Web Push 公鑰）與 `DATA_DIR`
  （訂閱儲存目錄，預設 `data/`）。金鑰產生與寄送端現況見 [docs/VAPID.md](docs/VAPID.md)。
- English: Installable PWA (bilingual `manifest.webmanifest`, original PNG
  icons, no external logo). The service worker precaches the app shell
  (home, offline page, manifest, icons) and serves same-origin API GETs
  stale-while-revalidate; an offline banner is shown and cached bike/dock
  counts may be stale — cannot-judge never means bikes are available.
  Map tiles/CDN are cross-origin and network-only, so the map may be
  blank offline. Install via the browser menu (Install app / Add to Home
  Screen) or the in-page install button when offered. Web Push is a
  subscription framework: without `VAPID_PUBLIC_KEY` the status is
  `cannot_judge` / not enabled and subscriptions are refused — no push
  success is ever faked. When configured, subscriptions are stored only
  in local `data/push_subscriptions.json` (mode 600, gitignored); this
  service reads no private key and sends no notifications itself. A PWA
  needs a secure context (HTTPS or localhost). Extra env vars:
  `VAPID_PUBLIC_KEY` (Web Push public key) and `DATA_DIR` (subscription
  storage directory, default `data/`). Key generation and honest sender status: [docs/VAPID.md](docs/VAPID.md).

## 地圖引擎 / Map engine

- 繁體中文：互動地圖使用 MapLibre GL JS 4.7.1 與 OpenFreeMap 向量圖磚（OpenStreetMap 資料）；NLSC 臺灣通用電子地圖與 WMS 疊圖仍可切換。縮放、拖曳、popup 與搜尋行為維持不變；無資料或無法判讀時不標示安全。
- English: Interactive maps use MapLibre GL JS 4.7.1 with OpenFreeMap vector tiles (OpenStreetMap data); NLSC e-Map raster and WMS overlays remain switchable. Zoom, pan, popups and search are preserved; missing or cannot-judge data is never shown as safe.

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。PMTiles：`GET /api/pmtiles` 目前 cannot_judge（writer 已納入、collection 未接線，絕不回空檔）。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
