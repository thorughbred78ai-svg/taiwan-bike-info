#!/usr/bin/env python3
"""Mock tests for bot.py (no token, no network)."""
import os
import sys

os.environ["TELEGRAM_ALLOWED_CHAT_IDS"] = "123"
sys.path.insert(0, os.path.dirname(__file__))
import bot

bot.api_get = lambda path, params=None: {
    "/api/stations": {"stations": [{"id": "500101001", "name_zh": "捷運科技大樓站",
        "rent_bikes": 16, "electric_bikes": None, "return_docks": 11, "capacity": 28,
        "address_zh": "復興南路二段235號前", "updated_at": "2026-12-25 18:59:04"}]},
    "/api/fare-estimate": {"county_zh": "桃園市", "minutes": 90, "estimated_pay_ntd": 10,
        "fare_before_subsidy_ntd": 30, "subsidy_ntd": 20, "note_zh": "估算"},
}[path]

assert "捷運科技大樓站" in bot.handle_command("/stations TaipeiOpen 科技", 123)
assert "NT$10" in bot.handle_command("/fare Taoyuan 90", 123)
assert "白名單" in bot.handle_command("/stations", 999)
assert "123" in bot.handle_command("/chatid", 123)
print("telegram mock tests ok")
