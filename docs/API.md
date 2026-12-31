# API 文件 / API Reference

Base: `http://127.0.0.1:8922`。TDX 金鑰以標頭 `X-TDX-Client-Id` / `X-TDX-Client-Secret` 傳入（或環境變數），本服務不儲存。
TDX keys are passed via `X-TDX-Client-Id` / `X-TDX-Client-Secret` headers (or env vars) and never stored.

## Datasets (`city`)

Keyless realtime: `TaipeiOpen` (default), `NewTaipeiOpen`, `TaoyuanOpen`.
TDX (user key): `Taipei`, `NewTaipei`, `Taoyuan`, `Taichung`, `Tainan`, `Kaohsiung`, `Hsinchu`, `HsinchuCounty`, `MiaoliCounty`, `ChanghuaCounty`, `YunlinCounty`, `ChiayiCounty`, `Chiayi`, `PingtungCounty`, `HualienCounty`, `TaitungCounty`.

## Endpoints

| Method | Path | 說明 / Description |
|---|---|---|
| GET | `/api/health` | 健康檢查 / health |
| GET | `/api/cities` | 資料集清單 / dataset list |
| GET | `/api/directory` | 22 縣市目錄：系統、費用、會員、官方連結、查詢方式 / 22-county directory |
| GET | `/api/sources` | 資料來源與實測紀錄 / sources and verification |
| GET | `/api/summary?city=` | 站數、可借/可還/電輔總數、行政區、縣市費用會員 / summary |
| GET | `/api/stations?city=&q=&district=&only_rent=1&only_return=1&only_electric=1&limit=` | 站點搜尋 / station search |
| GET | `/api/station?city=&id=` | 單站即時 / single station |
| GET | `/api/nearby?city=&lat=&lon=&radius=800&limit=30` | 座標鄰近站點（距離/步行估算）/ nearby by coordinates |
| GET | `/api/geocode?city=&q=` | 地址/地標/站名定位 / geocode |
| GET | `/api/nearby-address?city=&q=&radius=800` | 地址查鄰近站點 / nearby by address |
| GET | `/api/fare-estimate?county=Taipei&minutes=45&electric=0` | 費用估算 / fare estimate |
| POST | `/api/tdx/check` | 驗證 TDX 金鑰（不儲存）/ verify TDX key |
| GET | `/api/export/stations.geojson?city=` | GeoJSON 匯出 |
| GET | `/api/export/stations.csv?city=` | CSV 匯出 |
| GET | `/manifest.webmanifest` | PWA manifest（雙語名稱、原創 PNG icons）/ PWA manifest |
| GET | `/sw.js` | Service worker：app shell 預快取＋API stale-while-revalidate |
| GET | `/offline.html` | 雙語離線頁 / bilingual offline fallback page |
| GET | `/icons/icon-192.png` · `icon-512.png` · `icon-maskable-512.png` · `apple-touch-icon.png` | PWA icons |
| GET | `/api/push/status` | Web Push 狀態；未設 `VAPID_PUBLIC_KEY` 時 `status=cannot_judge`、`enabled=false` |
| POST | `/api/push/subscribe` | 本機儲存 PushSubscription（https endpoint＋keys）；未設 VAPID 回 503 `cannot_judge`；永不外送推播（`push_sent=false`） |
| POST | `/api/push/unsubscribe` | 依 `endpoint` 移除已儲存訂閱 |

Station fields: `id, name_zh/en, district_zh/en, address_zh/en, lat, lon, capacity, rent_bikes, return_docks, general_bikes, electric_bikes, active, updated_at` (+ `distance_m, walk_minutes` for nearby). `null` means upstream has no such detail (e.g. Taipei e-bike detail, MOOVO docks); never fabricated. Responses include `meta` with source, `stale` and `error`.

PWA/Web Push: subscriptions live only in local `data/push_subscriptions.json`
(mode 600, gitignored), are never logged or returned, and this service
sends no notifications itself. Without `VAPID_PUBLIC_KEY`, push is
`cannot_judge` / not enabled and subscribe is refused — success is never
faked. Offline API responses served from cache may be stale (bike/dock
counts included); with no cache the service worker returns 503
`cannot_judge`, which never means bikes or docks are available.

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。PMTiles：`GET /api/pmtiles` 目前 cannot_judge（writer 已納入、collection 未接線，絕不回空檔）。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
