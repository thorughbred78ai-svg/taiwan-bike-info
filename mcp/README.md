# MCP 整合說明 / MCP Integration

本專案未內建 MCP server；其 HTTP API 可直接由 MCP client 以工具形式包裝。
This project does not bundle an MCP server; its HTTP API can be wrapped as MCP tools directly.

建議工具對照 / Suggested tool mapping（base `http://127.0.0.1:8922`）：

| MCP tool | HTTP | 說明 / Description |
|---|---|---|
| `bike_directory` | `GET /api/directory` | 22 縣市系統/費用/會員/官方連結 |
| `bike_summary` | `GET /api/summary?city=` | 站數與可借/可還總數 |
| `bike_stations` | `GET /api/stations?city=&q=` | 站點搜尋與即時數量 |
| `bike_nearby` | `GET /api/nearby?city=&lat=&lon=&radius=` | 座標鄰近站點 |
| `bike_nearby_address` | `GET /api/nearby-address?city=&q=&radius=` | 地址查鄰近站點 |
| `bike_fare_estimate` | `GET /api/fare-estimate?county=&minutes=&electric=` | 費用估算 |

TDX 金鑰若需使用，由 MCP client 以 `X-TDX-Client-Id` / `X-TDX-Client-Secret` 標頭傳入；本服務不儲存金鑰。預設 `city=TaipeiOpen`，`NewTaipeiOpen`/`TaoyuanOpen` 亦免金鑰即時。引用即時數量時須標示資料時間與非官方。
If a TDX key is used, the MCP client passes it via headers; this service never stores it. Quote live counts with their update time and an unofficial label.
