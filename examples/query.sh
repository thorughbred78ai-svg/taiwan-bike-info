#!/usr/bin/env bash
set -euo pipefail
BASE=${BASE:-http://127.0.0.1:8922}
curl -s "$BASE/api/health"; echo
curl -s "$BASE/api/summary?city=TaipeiOpen" | head -c 600; echo
curl -s "$BASE/api/stations?city=TaoyuanOpen&only_electric=1&limit=3" | head -c 600; echo
curl -s "$BASE/api/nearby-address?city=TaipeiOpen&q=%E5%8F%B0%E5%8C%97101&radius=800" | head -c 600; echo
curl -s "$BASE/api/fare-estimate?county=Taoyuan&minutes=90"; echo
curl -s "$BASE/api/directory" | head -c 400; echo
