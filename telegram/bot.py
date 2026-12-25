#!/usr/bin/env python3
"""Telegram bot example for taiwan-bike-info (Python stdlib only).

Queries the local taiwan-bike-info API and can push an alert when a
subscribed station's rent bikes / return docks drop below a threshold.
Token comes only from TELEGRAM_BOT_TOKEN env; chat allowlist via
TELEGRAM_ALLOWED_CHAT_IDS. This is an example, not an official service.
Creator: HHHuang. License: MIT.
"""
import json
import os
import threading
import time
import urllib.parse
import urllib.request

API_BASE = os.environ.get("BIKE_API_BASE", "http://127.0.0.1:8922").rstrip("/")
DEFAULT_CITY = os.environ.get("BIKE_DEFAULT_CITY", "TaipeiOpen")
SUBS_FILE = os.environ.get("TELEGRAM_SUBSCRIPTIONS_FILE", os.path.join(os.path.dirname(__file__), "subscriptions.json"))
INTERVAL = max(15, int(os.environ.get("TELEGRAM_SUBSCRIPTION_INTERVAL_SECS", "60")))
DRY_RUN = os.environ.get("TELEGRAM_DRY_RUN") == "1"


def allowed_chat_ids():
    raw = os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS", "")
    return {int(x) for x in raw.split(",") if x.strip().lstrip("-").isdigit()}


def api_get(path, params=None):
    url = API_BASE + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    headers = {}
    if os.environ.get("TDX_CLIENT_ID") and os.environ.get("TDX_CLIENT_SECRET"):
        headers["X-TDX-Client-Id"] = os.environ["TDX_CLIENT_ID"]
        headers["X-TDX-Client-Secret"] = os.environ["TDX_CLIENT_SECRET"]
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode("utf-8"))


def fmt_station(s):
    def num(v):
        return "-" if v is None else str(v)
    dist = f" {round(s['distance_m'])}m" if s.get("distance_m") is not None else ""
    return (f"{s['name_zh']} ({s['id']}){dist}\n"
            f"  可借 {num(s.get('rent_bikes'))}（電輔 {num(s.get('electric_bikes'))}）"
            f" / 可還 {num(s.get('return_docks'))} / 總格 {num(s.get('capacity'))}\n"
            f"  {s.get('address_zh','')} · {s.get('updated_at','')}")


def load_subs():
    try:
        with open(SUBS_FILE, encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return []


def save_subs(subs):
    with open(SUBS_FILE, "w", encoding="utf-8") as f:
        json.dump(subs, f, ensure_ascii=False, indent=2)


def handle_command(text, chat_id):
    parts = text.strip().split()
    if not parts:
        return ""
    cmd, args = parts[0].split("@")[0].lower(), parts[1:]
    if cmd in ("/start", "/help"):
        return ("台灣公共自行車查詢（範例 Bot，非官方）\n"
                "/stations [city] [keyword] 站點搜尋\n"
                "/address [city] <address> 地址查鄰近站點\n"
                "/fare <county> <minutes> [electric] 費用估算\n"
                "/directory 22縣市目錄\n"
                "/subscribe <city> <station_id> <min_bikes> 訂閱低車量推播\n"
                "/subscriptions /unsubscribe <station_id>\n"
                "/chatid 顯示你的 chat id\n"
                f"預設 city={DEFAULT_CITY}（TaipeiOpen/NewTaipeiOpen/TaoyuanOpen 免金鑰）")
    if cmd == "/chatid":
        return f"chat id: {chat_id}"
    if chat_id not in allowed_chat_ids():
        return "此 chat 不在白名單（TELEGRAM_ALLOWED_CHAT_IDS），僅可使用 /start 與 /chatid。"
    try:
        if cmd == "/stations":
            city = args[0] if args and args[0][0].isupper() else DEFAULT_CITY
            kw = " ".join(args[1:] if city != DEFAULT_CITY or (args and args[0] == city) else args)
            data = api_get("/api/stations", {"city": city, "q": kw, "limit": 8})
            lines = [fmt_station(s) for s in data["stations"]]
            return "\n".join(lines) or "查無站點。"
        if cmd == "/address":
            if not args:
                return "用法：/address [city] <地址或地標>"
            city = args[0] if args[0][0].isupper() and len(args) > 1 else DEFAULT_CITY
            addr = " ".join(args[1:] if city != DEFAULT_CITY else args)
            data = api_get("/api/nearby-address", {"city": city, "q": addr, "radius": 800, "limit": 8})
            if not data.get("stations"):
                return data.get("error", "附近無站點，請換地標或放大範圍。")
            return "\n".join(fmt_station(s) for s in data["stations"])
        if cmd == "/fare":
            if len(args) < 2:
                return "用法：/fare <county> <minutes> [electric]，例 /fare Taoyuan 90"
            data = api_get("/api/fare-estimate", {
                "county": args[0], "minutes": args[1],
                "electric": "1" if len(args) > 2 and args[2] == "electric" else "0"})
            if data.get("estimated_pay_ntd") is None:
                return f"{data['county_zh']}：{data['note_zh']}"
            return (f"{data['county_zh']} {data['minutes']} 分鐘估計實付 NT${data['estimated_pay_ntd']}"
                    f"（原價 NT${data['fare_before_subsidy_ntd']}，補助 NT${data['subsidy_ntd']}）\n{data['note_zh']}")
        if cmd == "/directory":
            data = api_get("/api/directory")
            return "\n".join(
                f"{c['name_zh']}：{c['system_zh']}（{','.join(c['access'])}）{c['official_url']}"
                for c in data["counties"])
        if cmd == "/subscribe":
            if len(args) < 3:
                return "用法：/subscribe <city> <station_id> <min_bikes>"
            subs = [s for s in load_subs() if not (s["chat_id"] == chat_id and s["station_id"] == args[1])]
            subs.append({"chat_id": chat_id, "city": args[0], "station_id": args[1],
                         "min_bikes": int(args[2]), "alerted": False})
            save_subs(subs)
            return f"已訂閱 {args[0]} 站 {args[1]}：可借低於 {args[2]} 台時推播。"
        if cmd == "/subscriptions":
            mine = [s for s in load_subs() if s["chat_id"] == chat_id]
            return "\n".join(f"{s['city']} {s['station_id']} < {s['min_bikes']} 台" for s in mine) or "無訂閱。"
        if cmd == "/unsubscribe":
            if not args:
                return "用法：/unsubscribe <station_id>"
            save_subs([s for s in load_subs() if not (s["chat_id"] == chat_id and s["station_id"] == args[0])])
            return "已取消訂閱。"
    except Exception as e:  # upstream/API errors are reported, never faked
        return f"查詢失敗：{e}"
    return "未知指令，輸入 /help。"


def tg_call(token, method, payload):
    if DRY_RUN:
        print(f"[dry-run] {method}: {payload}")
        return {"ok": True, "result": []}
    req = urllib.request.Request(
        f"https://api.telegram.org/bot{token}/{method}",
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=40) as resp:
        return json.loads(resp.read().decode("utf-8"))


def check_subscriptions(token):
    while True:
        time.sleep(INTERVAL)
        subs = load_subs()
        changed = False
        for s in subs:
            if s["chat_id"] not in allowed_chat_ids():
                continue
            try:
                data = api_get("/api/station", {"city": s["city"], "id": s["station_id"]})
                rent = data["station"].get("rent_bikes")
            except Exception:
                continue
            low = rent is not None and rent < s["min_bikes"]
            if low and not s.get("alerted"):
                tg_call(token, "sendMessage", {"chat_id": s["chat_id"],
                        "text": "低車量提醒：\n" + fmt_station(data["station"])})
                s["alerted"] = True
                changed = True
            elif not low and s.get("alerted"):
                s["alerted"] = False
                changed = True
        if changed:
            save_subs(subs)


def main():
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    if not token:
        raise SystemExit("TELEGRAM_BOT_TOKEN env is required (never put it in files or chat)")
    threading.Thread(target=check_subscriptions, args=(token,), daemon=True).start()
    offset = 0
    while True:
        try:
            updates = tg_call(token, "getUpdates", {"offset": offset, "timeout": 30})
            for u in updates.get("result", []):
                offset = u["update_id"] + 1
                msg = u.get("message") or {}
                text, chat_id = msg.get("text", ""), (msg.get("chat") or {}).get("id")
                if text and chat_id is not None:
                    reply = handle_command(text, chat_id)
                    if reply:
                        tg_call(token, "sendMessage", {"chat_id": chat_id, "text": reply[:4000]})
        except Exception as e:
            print(f"poll error: {e}")
            time.sleep(5)


if __name__ == "__main__":
    main()
