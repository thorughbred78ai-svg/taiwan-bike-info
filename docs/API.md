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

Station fields: `id, name_zh/en, district_zh/en, address_zh/en, lat, lon, capacity, rent_bikes, return_docks, general_bikes, electric_bikes, active, updated_at` (+ `distance_m, walk_minutes` for nearby). `null` means upstream has no such detail (e.g. Taipei e-bike detail, MOOVO docks); never fabricated. Responses include `meta` with source, `stale` and `error`.
