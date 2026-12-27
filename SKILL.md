---
name: taiwan-bike-info
description: 台灣公共自行車使用平台（Rust axum, 127.0.0.1:8922）：GIS 站點、即時可借車輛/電輔車/可還空位、費用與會員加入方式、地址查鄰近站點。免金鑰臺北/新北/桃園即時；16 個有系統縣市可經使用者自填 TDX 金鑰查詢（不儲存）；22 縣市目錄。Use for Taiwan public bike (YouBike/MOOVO) stations, live bikes/docks, fares, membership and nearby-by-address.
---

# 台灣公共自行車使用平台 / Taiwan Public Bike Platform

創作者 Creator: HHHuang。授權 License: MIT。非官方，即時數量與費用以營運單位為準。

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8922
# 或 systemd socket activation（systemd/ 目錄），閒置 600 秒自動退出
```

## 資料來源（2026-12-25 實測）/ Sources (verified 2026-12-25)

- `city=TaipeiOpen`（預設，免金鑰）：臺北 YouBike2.0 即時，實測 1,836 站，無電輔明細。
- `city=NewTaipeiOpen`（免金鑰）：新北 YouBike2.0 即時，實測 1,644 站，含電輔明細。
- `city=TaoyuanOpen`（免金鑰）：桃園 YouBike2.0 即時，實測 767 站，含電輔明細。
- `city=Taichung|Tainan|Kaohsiung|Hsinchu|...|TaitungCounty`：交通部 TDX Bike Station+Availability，使用者自填金鑰（標頭或環境變數，不儲存）；訪客配額極低，2026-12-25 實測 429。臺中開放資料舊資源實測無資料，故走 TDX。
- `GET /api/directory`：22 縣市系統/費用/會員/官方連結；基隆、南投、宜蘭、澎湖、金門、連江無系統。
- 地址定位：站名比對＋Nominatim；門牌常查無，改用地標/站名/地圖點選。未公開文件化 API 不串接。

## 常用 API / API

- `GET /api/directory` 22 縣市目錄
- `GET /api/summary?city=TaipeiOpen` 彙總＋費用會員
- `GET /api/stations?city=&q=&only_rent=1&only_electric=1` 站點搜尋
- `GET /api/nearby?city=&lat=&lon=&radius=800` 鄰近站點
- `GET /api/nearby-address?city=&q=台北101&radius=800` 地址查鄰近站點
- `GET /api/fare-estimate?county=Taoyuan&minutes=90&electric=0` 費用估算
- `GET /api/export/stations.geojson`、`GET /api/export/stations.csv`
- PWA: `GET /manifest.webmanifest`, `GET /sw.js`, `GET /offline.html`; push status `GET /api/push/status` (`cannot_judge` when `VAPID_PUBLIC_KEY` unset; subscriptions stored locally only, never sent by this service)

完整文件見 docs/API.md；MCP 整合說明見 mcp/README.md。
