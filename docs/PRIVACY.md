# 隱私說明 / Privacy

## 繁體中文
- 本工具**不蒐集、不上傳**使用者資料，無追蹤、無分析 SDK。
- API key / token 只存本機環境變數或本機設定檔（建議權限 600），不寫入 repo、不回傳前端。
- 本機服務預設綁定 `127.0.0.1`；使用者輸入資料只存本機（若有）。
- 外部連線（依原始碼實際 endpoint 盤點）：
- `api.telegram.org`
- `data.ntpc.gov.tw`
- `img.shields.io`
- `newdatacenter.taichung.gov.tw`
- `nominatim.openstreetmap.org`
- `opendata.tycg.gov.tw`
- `tcgbusfs.blob.core.windows.net`
- `tdx.transportdata.tw`
- `tile.openstreetmap.org`
- `unpkg.com`
- `wmts.nlsc.gov.tw`
- `www.e-land.gov.tw`
- `www.kinmen.gov.tw`
- `www.klcg.gov.tw`
- `www.matsu.gov.tw`
- 匯入檔案時請勿含個人資料；範例資料為合成/公開資料。重要決策請依主管機關與專業判斷。

## English
- This tool **does not collect or upload** user data; no tracking or analytics SDK.
- API keys/tokens stay in local environment variables or local config (mode 600 recommended), never in the repo or returned to the frontend.
- Local service binds `127.0.0.1` by default; user input is stored locally only (if at all).
- External connections (inventoried from actual endpoints in source):
- `api.telegram.org`
- `data.ntpc.gov.tw`
- `img.shields.io`
- `newdatacenter.taichung.gov.tw`
- `nominatim.openstreetmap.org`
- `opendata.tycg.gov.tw`
- `tcgbusfs.blob.core.windows.net`
- `tdx.transportdata.tw`
- `tile.openstreetmap.org`
- `unpkg.com`
- `wmts.nlsc.gov.tw`
- `www.e-land.gov.tw`
- `www.kinmen.gov.tw`
- `www.klcg.gov.tw`
- `www.matsu.gov.tw`
- Do not import files containing personal data; sample data is synthetic/public. Rely on competent authorities and professional judgement for important decisions.
- PWA: the service worker caches the app shell and same-origin API GET
  responses in the browser only; map tiles/CDN are network-only. / PWA：
  service worker 僅在瀏覽器快取 app shell 與同源 API GET 回應；地圖圖磚
  與 CDN 僅走網路。
- Web Push subscriptions (endpoint + keys), when `VAPID_PUBLIC_KEY` is
  configured, are stored only in local `data/push_subscriptions.json`
  (mode 600, gitignored), never logged, returned, or sent anywhere by
  this service. Without the key, push is `cannot_judge` and nothing is
  stored. / Web Push 訂閱（endpoint＋keys）僅在設定 `VAPID_PUBLIC_KEY`
  時儲存於本機 `data/push_subscriptions.json`（600、gitignore），不記錄、
  不回傳、不外送；未設定時為 `cannot_judge` 且不儲存任何訂閱。
