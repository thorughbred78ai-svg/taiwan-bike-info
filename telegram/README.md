# Telegram Bot 範例 / Telegram Bot Example

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

Python 標準函式庫（零相依）範例：查詢本機 taiwan-bike-info API（預設 `http://127.0.0.1:8922`），並支援訂閱某站可借車輛低於門檻時推播。非官方服務，即時數量以營運單位為準。

### 安全原則

- Token 只放環境變數 `TELEGRAM_BOT_TOKEN`，不寫進程式、不進 repo、不印 log；`.env` 已 gitignore。
- `TELEGRAM_ALLOWED_CHAT_IDS` 白名單：名單外只能用 `/start`、`/chatid`。
- 選填 TDX 金鑰只以標頭傳給本機 API，不傳給 Telegram、不儲存。
- Bot 只連本機 API 與 `api.telegram.org`；本機服務維持綁 `127.0.0.1`，不要為了 Bot 對外開放 8922。

### 快速開始

```bash
cargo run --release   # 先啟動平台，確認 curl -s http://127.0.0.1:8922/api/health
export TELEGRAM_BOT_TOKEN='...'          # 向 @BotFather 取得，勿貼進檔案或聊天
export TELEGRAM_ALLOWED_CHAT_IDS='123456789'  # 先傳 /chatid 查自己的 id
python3 telegram/bot.py
python3 telegram/test_bot.py   # 免 token mock 測試
```

### 指令

`/stations [city] [keyword]`、`/address [city] <地址>`、`/fare <county> <minutes> [electric]`、`/directory`、`/subscribe <city> <station_id> <min_bikes>`、`/subscriptions`、`/unsubscribe <station_id>`、`/chatid`、`/help`。環境變數：`BIKE_API_BASE`、`BIKE_DEFAULT_CITY`（預設 TaipeiOpen）、`TDX_CLIENT_ID`/`TDX_CLIENT_SECRET`（選填）、`TELEGRAM_SUBSCRIPTIONS_FILE`、`TELEGRAM_SUBSCRIPTION_INTERVAL_SECS`、`TELEGRAM_DRY_RUN=1`。範本見 [.env.example](.env.example)（只有佔位字串）。

## English

Stdlib-only Python example querying the local taiwan-bike-info API (default `http://127.0.0.1:8922`), with low-bike subscription alerts. Unofficial; live counts follow operators. Token only via `TELEGRAM_BOT_TOKEN` env, chat allowlist via `TELEGRAM_ALLOWED_CHAT_IDS`, optional TDX key forwarded only to the local API. Commands: `/stations`, `/address`, `/fare`, `/directory`, `/subscribe`, `/subscriptions`, `/unsubscribe`, `/chatid`, `/help`. Run `python3 telegram/test_bot.py` for token-free mock tests.
