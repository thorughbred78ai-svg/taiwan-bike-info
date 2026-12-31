// 台灣公共自行車使用平台 / Taiwan Public Bike Platform
// Creator: HHHuang. License: MIT.
//
// 資料來源（2026-12-25 實測，免金鑰優先）：
//   1. 臺北市 YouBike2.0 即時資訊（臺北市資料大平臺，免金鑰）
//      https://tcgbusfs.blob.core.windows.net/dotapp/youbike/v2/youbike_immediate.json
//      實測 HTTP 200、1,836 站，含可借/可還/總格/座標/地址/營運狀態，
//      無電輔車明細欄位（如實標示 null，不假造）。
//   2. 新北市 YouBike2.0 即時資訊（新北市資料開放平臺，免金鑰）
//      https://data.ntpc.gov.tw/api/datasets/010E5B15-3823-4B20-B401-B1CF000550C5/json?page=0&size=5000
//      實測 HTTP 200、1,644 站，含 yb2_quantity/eyb_quantity 電輔明細。
//   3. 桃園市 YouBike2.0 即時資訊（桃園資料開放平台，免金鑰）
//      https://opendata.tycg.gov.tw/api/v1/dataset.api_access?rid=08274d61-edbe-419d-8fcc-7a643831283d&format=json&limit=2000
//      實測 HTTP 200、767 站，sbi_detail 含 yb2/eyb 明細；不帶 limit 只回 20 站。
//   4. 臺中市開放資料舊 resource id 2026-12-25 實測回 success=false 無資料，
//      故臺中改走 TDX 金鑰路徑並如實標示，不串未公開文件化 API
//      （YouBike 官網地圖統一 feed 非公開文件化，本平台不使用）。
//   5. 交通部 TDX 公共自行車 Station + Availability（16 個有公共自行車縣市：
//      YouBike 13 縣市 + MOOVO 彰化/雲林/花蓮）。使用者自填 Client Id/Secret
//      經本機換 token（記憶體快取），不儲存、不記錄、不外傳至 TDX 以外。
//      2026-12-25 訪客模式實測回 HTTP 429（配額用盡），如實回報不假造。
//   6. 地址定位：站名比對 + OpenStreetMap Nominatim（免金鑰）；門牌常查無，
//      改用地標/站名/地圖點選。
// 費率/會員資訊整理自 YouBike、MOOVO 官方公開說明（2026-12-25 查核），
// 補助依借車縣市與身分而異，實際以營運單位公告為準。
// 上游抓取以系統 curl 子程序進行；即時資料快取 60 秒，失敗保留舊資料標 stale。

#[cfg(feature = "mimalloc")]
service_core::define_global_allocator!();

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod ai_feature;
mod ai_status;
#[allow(dead_code)]
mod pmtiles;
const INDEX: &str = include_str!("index.html");
const REALTIME_TTL_SECS: u64 = 60;
const TAIPEI_URL: &str = "https://tcgbusfs.blob.core.windows.net/dotapp/youbike/v2/youbike_immediate.json";
const NEW_TAIPEI_URL: &str = "https://data.ntpc.gov.tw/api/datasets/010E5B15-3823-4B20-B401-B1CF000550C5/json?page=0&size=5000";
const TAOYUAN_URL: &str = "https://opendata.tycg.gov.tw/api/v1/dataset.api_access?rid=08274d61-edbe-419d-8fcc-7a643831283d&format=json&limit=2000";
const TDX_BASE: &str = "https://tdx.transportdata.tw/api/basic";
const TDX_TOKEN_URL: &str = "https://tdx.transportdata.tw/auth/realms/TDXConnect/protocol/openid-connect/token";
const APP_UA: &str = "taiwan-bike-info/1.0 (open source; contact via GitHub)";

// (dataset code, zh, en, lat, lon, keyless?)
const CITIES: &[(&str, &str, &str, f64, f64, bool)] = &[
    ("TaipeiOpen", "臺北市（開放資料・免金鑰）", "Taipei (open data, no key)", 25.033, 121.565, true),
    ("NewTaipeiOpen", "新北市（開放資料・免金鑰）", "New Taipei (open data, no key)", 25.012, 121.465, true),
    ("TaoyuanOpen", "桃園市（開放資料・免金鑰）", "Taoyuan (open data, no key)", 24.994, 121.301, true),
    ("Taipei", "臺北市（TDX）", "Taipei (TDX)", 25.033, 121.565, false),
    ("NewTaipei", "新北市（TDX）", "New Taipei (TDX)", 25.012, 121.465, false),
    ("Taoyuan", "桃園市（TDX）", "Taoyuan (TDX)", 24.994, 121.301, false),
    ("Taichung", "臺中市（TDX）", "Taichung (TDX)", 24.138, 120.686, false),
    ("Tainan", "臺南市（TDX）", "Tainan (TDX)", 22.999, 120.227, false),
    ("Kaohsiung", "高雄市（TDX）", "Kaohsiung (TDX)", 22.627, 120.301, false),
    ("Hsinchu", "新竹市（TDX）", "Hsinchu City (TDX)", 24.804, 120.971, false),
    ("HsinchuCounty", "新竹縣（TDX）", "Hsinchu County (TDX)", 24.839, 121.012, false),
    ("MiaoliCounty", "苗栗縣（TDX）", "Miaoli County (TDX)", 24.560, 120.821, false),
    ("ChanghuaCounty", "彰化縣 MOOVO（TDX）", "Changhua County MOOVO (TDX)", 24.052, 120.516, false),
    ("YunlinCounty", "雲林縣 MOOVO（TDX）", "Yunlin County MOOVO (TDX)", 23.709, 120.431, false),
    ("ChiayiCounty", "嘉義縣（TDX）", "Chiayi County (TDX)", 23.452, 120.255, false),
    ("Chiayi", "嘉義市（TDX）", "Chiayi City (TDX)", 23.480, 120.449, false),
    ("PingtungCounty", "屏東縣（TDX）", "Pingtung County (TDX)", 22.551, 120.549, false),
    ("HualienCounty", "花蓮縣 MOOVO（TDX）", "Hualien County MOOVO (TDX)", 23.973, 121.601, false),
    ("TaitungCounty", "臺東縣（TDX）", "Taitung County (TDX)", 22.758, 121.144, false),
];

fn city_meta(code: &str) -> Option<&'static (&'static str, &'static str, &'static str, f64, f64, bool)> {
    CITIES.iter().find(|c| c.0 == code)
}

/// County directory entry: system, fare, membership, official link, access.
/// subsidy_first: (minutes covered, NT$ subsidy for general bike, NT$ subsidy for e-bike)
/// used only by the fare estimator; 0 = no general subsidy.
struct County {
    code: &'static str,
    zh: &'static str,
    en: &'static str,
    dataset: &'static str, // "" when no public bike system
    system_zh: &'static str,
    system_en: &'static str,
    access: &'static [&'static str],
    official_name_zh: &'static str,
    official_name_en: &'static str,
    official_url: &'static str,
    fare_zh: &'static str,
    fare_en: &'static str,
    member_zh: &'static str,
    member_en: &'static str,
    note_zh: &'static str,
    note_en: &'static str,
    subsidy_minutes: u32,
    subsidy_general: i64,
    subsidy_electric: i64,
    base_general: i64,  // NT$ per 30 min, first tier
    base_electric: i64,
}

const YB_FARE: &str = "YouBike 2.0：前4小時每30分鐘10元、4–8小時20元、8小時後40元；2.0E電輔：前2小時每30分鐘20元、之後40元（未滿30分鐘以30分鐘計）";
const YB_FARE_EN: &str = "YouBike 2.0: NT$10/30min for first 4h, NT$20 for 4-8h, NT$40 after 8h; 2.0E e-bike: NT$20/30min for first 2h, NT$40 after (partial 30min counts as full)";
const YB_MEMBER: &str = "YouBike官方App或官網註冊（台灣手機門號簡訊驗證＋身分證/居留證/護照號碼投保免費公共自行車傷害險），綁定悠遊卡/一卡通靠卡借車，或App綁信用卡/電子支付掃碼借車；會員全台YouBike縣市通用。無會員可用App「單次租車」信用卡預授權3,000元（120小時），不享補助";
const YB_MEMBER_EN: &str = "Register in the YouBike app or website (Taiwan mobile SMS verification + ID/ARC/passport number for free public-bike injury insurance), bind EasyCard/iPASS to tap-and-ride, or bind credit card/e-payment in the app for QR rental; one membership works in all YouBike counties. Non-members can use single rental in the app with a NT$3,000 credit-card pre-authorization (120h), without subsidies";
const MOOVO_FARE: &str = "MOOVO智慧自行車每30分鐘10元、電動輔助每30分鐘20元（固定費率，未滿30分鐘以30分鐘計）";
const MOOVO_FARE_EN: &str = "MOOVO smart bike NT$10/30min, e-assist NT$20/30min (flat rate; partial 30min counts as full)";
const MOOVO_MEMBER: &str = "MOOVO官方App或官網以手機號碼註冊，綁定悠遊卡/一卡通/iCash感應借車，或App綁信用卡/簽帳金融卡掃碼借車；註冊時填寫免費自行車傷害險。與YouBike帳號不互通";
const MOOVO_MEMBER_EN: &str = "Register with a mobile number in the MOOVO app or website, bind EasyCard/iPASS/iCash to tap-and-ride, or bind a credit/debit card in the app for QR rental; complete the free bike injury insurance at registration. Not interchangeable with YouBike accounts";
const NONE_FARE: &str = "無公共自行車系統，無統一費率；民間租車店價格自訂";
const NONE_FARE_EN: &str = "No public bike system and no unified fare; private rental shops set their own prices";
const NONE_MEMBER: &str = "無公共自行車會員系統；可洽民間租車店或觀光單位活動";
const NONE_MEMBER_EN: &str = "No public bike membership system; use private rental shops or tourism programs";

const COUNTIES: &[County] = &[
    County { code:"Taipei", zh:"臺北市", en:"Taipei City", dataset:"TaipeiOpen", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["keyless_realtime","tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"免金鑰即時串接臺北開放資料（實測1,836站，無電輔明細）；2.0前30分鐘免費（市府補助），2.0E無補助；雙北可互借互還", note_en:"Keyless realtime via Taipei open data (verified 1,836 stations, no e-bike detail); first 30min free for 2.0 (city subsidy), no subsidy for 2.0E; Taipei/New Taipei cross-return allowed", subsidy_minutes:30, subsidy_general:10, subsidy_electric:0, base_general:10, base_electric:20 },
    County { code:"NewTaipei", zh:"新北市", en:"New Taipei City", dataset:"NewTaipeiOpen", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["keyless_realtime","tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"免金鑰即時串接新北開放資料（實測1,644站，含電輔明細）；2.0前30分鐘免費，2.0E無補助；雙北可互借互還", note_en:"Keyless realtime via New Taipei open data (verified 1,644 stations, with e-bike detail); first 30min free for 2.0, no subsidy for 2.0E; Taipei/New Taipei cross-return allowed", subsidy_minutes:30, subsidy_general:10, subsidy_electric:0, base_general:10, base_electric:20 },
    County { code:"Taoyuan", zh:"桃園市", en:"Taoyuan City", dataset:"TaoyuanOpen", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["keyless_realtime","tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"免金鑰即時串接桃園開放資料（實測767站，含電輔明細）；2.0前60分鐘免費，2.0E無補助", note_en:"Keyless realtime via Taoyuan open data (verified 767 stations, with e-bike detail); first 60min free for 2.0, no subsidy for 2.0E", subsidy_minutes:60, subsidy_general:20, subsidy_electric:0, base_general:10, base_electric:20 },
    County { code:"Taichung", zh:"臺中市", en:"Taichung City", dataset:"Taichung", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰（臺中開放資料舊資源2026-12-25實測回success=false無資料）；2.0前30分鐘免費，2.0E前30分鐘10元", note_en:"TDX key needed here (Taichung open-data legacy resource returned success=false with no data on 2026-12-25); first 30min free for 2.0, NT$10 for 2.0E", subsidy_minutes:30, subsidy_general:10, subsidy_electric:10, base_general:10, base_electric:20 },
    County { code:"Tainan", zh:"臺南市", en:"Tainan City", dataset:"Tainan", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；市民卡前30分鐘半價補助、TPASS前30分鐘免費（期限依市府公告），一般會員無前30分鐘補助，估算不含身分優惠", note_en:"TDX key needed here; citizen-card half-price first 30min and TPASS free first 30min (per city announcements); no general first-30min subsidy, estimator excludes identity discounts", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:10, base_electric:20 },
    County { code:"Kaohsiung", zh:"高雄市", en:"Kaohsiung City", dataset:"Kaohsiung", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；前30分鐘補助5元（2.0實付5元）", note_en:"TDX key needed here; NT$5 subsidy for first 30min (pay NT$5 for 2.0)", subsidy_minutes:30, subsidy_general:5, subsidy_electric:5, base_general:10, base_electric:20 },
    County { code:"Keelung", zh:"基隆市", en:"Keelung City", dataset:"", system_zh:"無公共自行車系統（評估/計畫中）", system_en:"No public bike system (under evaluation/planning)", access:&["official_site"], official_name_zh:"基隆市政府", official_name_en:"Keelung City Government", official_url:"https://www.klcg.gov.tw/", fare_zh:NONE_FARE, fare_en:NONE_FARE_EN, member_zh:NONE_MEMBER, member_en:NONE_MEMBER_EN, note_zh:"目前無公共自行車站點，不假造資料", note_en:"No public bike stations at present; no data is fabricated", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:0, base_electric:0 },
    County { code:"Hsinchu", zh:"新竹市", en:"Hsinchu City", dataset:"Hsinchu", system_zh:"YouBike 2.0/2.0E（含新竹科學園區）", system_en:"YouBike 2.0/2.0E (incl. Hsinchu Science Park)", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；無前30分鐘補助；竹科為獨立服務區，跨區還車可能收調度費", note_en:"TDX key needed here; no first-30min subsidy; the Science Park is a separate service area and cross-area return may incur a dispatch fee", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:10, base_electric:20 },
    County { code:"HsinchuCounty", zh:"新竹縣", en:"Hsinchu County", dataset:"HsinchuCounty", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；無前30分鐘補助", note_en:"TDX key needed here; no first-30min subsidy", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:10, base_electric:20 },
    County { code:"MiaoliCounty", zh:"苗栗縣", en:"Miaoli County", dataset:"MiaoliCounty", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；2.0前30分鐘免費，2.0E前30分鐘10元", note_en:"TDX key needed here; first 30min free for 2.0, NT$10 for 2.0E", subsidy_minutes:30, subsidy_general:10, subsidy_electric:10, base_general:10, base_electric:20 },
    County { code:"ChanghuaCounty", zh:"彰化縣", en:"Changhua County", dataset:"ChanghuaCounty", system_zh:"MOOVO智慧自行車/電輔車", system_en:"MOOVO smart bike / e-assist", access:&["tdx_key","official_site"], official_name_zh:"MOOVO", official_name_en:"MOOVO", official_url:"https://www.ridemoovo.com/", fare_zh:MOOVO_FARE, fare_en:MOOVO_FARE_EN, member_zh:MOOVO_MEMBER, member_en:MOOVO_MEMBER_EN, note_zh:"本平台需TDX金鑰；彰化起租前30分鐘補助5元（智慧車實付5元、電輔15元），彰雲可互跨還車免調度費；MOOVO無樁，TDX可還空位可能無資料（如實顯示—）", note_en:"TDX key needed here; NT$5 first-30min subsidy when renting in Changhua (pay NT$5 smart / NT$15 e-assist), Changhua-Yunlin cross-return free; MOOVO is dockless so TDX return-dock counts may be absent (shown as -)", subsidy_minutes:30, subsidy_general:5, subsidy_electric:5, base_general:10, base_electric:20 },
    County { code:"NantouCounty", zh:"南投縣", en:"Nantou County", dataset:"", system_zh:"無公共自行車系統（評估/計畫中）", system_en:"No public bike system (under evaluation/planning)", access:&["official_site"], official_name_zh:"南投縣政府", official_name_en:"Nantou County Government", official_url:"https://www.nantou.gov.tw/", fare_zh:NONE_FARE, fare_en:NONE_FARE_EN, member_zh:NONE_MEMBER, member_en:NONE_MEMBER_EN, note_zh:"目前無公共自行車站點（日月潭等為民間租車），不假造資料", note_en:"No public bike stations at present (Sun Moon Lake rentals are private); no data is fabricated", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:0, base_electric:0 },
    County { code:"YunlinCounty", zh:"雲林縣", en:"Yunlin County", dataset:"YunlinCounty", system_zh:"MOOVO智慧自行車/電輔車", system_en:"MOOVO smart bike / e-assist", access:&["tdx_key","official_site"], official_name_zh:"MOOVO", official_name_en:"MOOVO", official_url:"https://www.ridemoovo.com/", fare_zh:MOOVO_FARE, fare_en:MOOVO_FARE_EN, member_zh:MOOVO_MEMBER, member_en:MOOVO_MEMBER_EN, note_zh:"本平台需TDX金鑰；雲林起租前30分鐘補助10元（智慧車免費、電輔10元），彰雲可互跨還車免調度費；MOOVO無樁，可還空位可能無資料", note_en:"TDX key needed here; NT$10 first-30min subsidy when renting in Yunlin (smart free / e-assist NT$10), Changhua-Yunlin cross-return free; MOOVO is dockless so return-dock counts may be absent", subsidy_minutes:30, subsidy_general:10, subsidy_electric:10, base_general:10, base_electric:20 },
    County { code:"ChiayiCounty", zh:"嘉義縣", en:"Chiayi County", dataset:"ChiayiCounty", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；2.0前30分鐘免費，2.0E前30分鐘補助10元；嘉義縣市可互借互還（依官方公告）", note_en:"TDX key needed here; first 30min free for 2.0, NT$10 subsidy for 2.0E; Chiayi County/City cross-return per official announcements", subsidy_minutes:30, subsidy_general:10, subsidy_electric:10, base_general:10, base_electric:20 },
    County { code:"Chiayi", zh:"嘉義市", en:"Chiayi City", dataset:"Chiayi", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；2.0前30分鐘免費，2.0E前30分鐘10元", note_en:"TDX key needed here; first 30min free for 2.0, NT$10 for 2.0E", subsidy_minutes:30, subsidy_general:10, subsidy_electric:10, base_general:10, base_electric:20 },
    County { code:"PingtungCounty", zh:"屏東縣", en:"Pingtung County", dataset:"PingtungCounty", system_zh:"YouBike 2.0/2.0E", system_en:"YouBike 2.0/2.0E", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:YB_FARE, fare_en:YB_FARE_EN, member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；2.0前30分鐘免費，2.0E無補助", note_en:"TDX key needed here; first 30min free for 2.0, no subsidy for 2.0E", subsidy_minutes:30, subsidy_general:10, subsidy_electric:0, base_general:10, base_electric:20 },
    County { code:"YilanCounty", zh:"宜蘭縣", en:"Yilan County", dataset:"", system_zh:"無公共自行車系統（評估/計畫中）", system_en:"No public bike system (under evaluation/planning)", access:&["official_site"], official_name_zh:"宜蘭縣政府", official_name_en:"Yilan County Government", official_url:"https://www.e-land.gov.tw/", fare_zh:NONE_FARE, fare_en:NONE_FARE_EN, member_zh:NONE_MEMBER, member_en:NONE_MEMBER_EN, note_zh:"目前無公共自行車站點，不假造資料", note_en:"No public bike stations at present; no data is fabricated", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:0, base_electric:0 },
    County { code:"HualienCounty", zh:"花蓮縣", en:"Hualien County", dataset:"HualienCounty", system_zh:"MOOVO智慧自行車/電輔車", system_en:"MOOVO smart bike / e-assist", access:&["tdx_key","official_site"], official_name_zh:"MOOVO", official_name_en:"MOOVO", official_url:"https://www.ridemoovo.com/", fare_zh:MOOVO_FARE, fare_en:MOOVO_FARE_EN, member_zh:MOOVO_MEMBER, member_en:MOOVO_MEMBER_EN, note_zh:"本平台需TDX金鑰；花蓮補助依縣府/MOOVO公告，估算不含補助；MOOVO無樁，可還空位可能無資料", note_en:"TDX key needed here; Hualien subsidies follow county/MOOVO announcements and are excluded from the estimator; MOOVO is dockless so return-dock counts may be absent", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:10, base_electric:20 },
    County { code:"TaitungCounty", zh:"臺東縣", en:"Taitung County", dataset:"TaitungCounty", system_zh:"YouBike 2.0/2.0E（臺東費率）", system_en:"YouBike 2.0/2.0E (Taitung rates)", access:&["tdx_key","official_site"], official_name_zh:"YouBike微笑單車", official_name_en:"YouBike", official_url:"https://www.youbike.com.tw/", fare_zh:"臺東YouBike 2.0：前4小時每30分鐘12元、4–8小時24元、8小時後48元；2.0E：前2小時每30分鐘25元、之後50元；前30分鐘補助12元", fare_en:"Taitung YouBike 2.0: NT$12/30min first 4h, NT$24 for 4-8h, NT$48 after; 2.0E: NT$25/30min first 2h, NT$50 after; NT$12 subsidy for first 30min", member_zh:YB_MEMBER, member_en:YB_MEMBER_EN, note_zh:"本平台需TDX金鑰；臺東基本費率與補助不同於西部縣市", note_en:"TDX key needed here; Taitung base rates and subsidy differ from western counties", subsidy_minutes:30, subsidy_general:12, subsidy_electric:12, base_general:12, base_electric:25 },
    County { code:"PenghuCounty", zh:"澎湖縣", en:"Penghu County", dataset:"", system_zh:"無固定公共自行車系統", system_en:"No fixed public bike system", access:&["official_site"], official_name_zh:"澎湖縣政府", official_name_en:"Penghu County Government", official_url:"https://www.penghu.gov.tw/", fare_zh:NONE_FARE, fare_en:NONE_FARE_EN, member_zh:NONE_MEMBER, member_en:NONE_MEMBER_EN, note_zh:"無24小時固定樁公共系統，以民間觀光租車為主，不假造資料", note_en:"No 24h docked public system; mainly private tourist rentals; no data is fabricated", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:0, base_electric:0 },
    County { code:"KinmenCounty", zh:"金門縣", en:"Kinmen County", dataset:"", system_zh:"無公共自行車系統（K-Bike已停止運作）", system_en:"No public bike system (K-Bike discontinued)", access:&["official_site"], official_name_zh:"金門縣政府", official_name_en:"Kinmen County Government", official_url:"https://www.kinmen.gov.tw/", fare_zh:NONE_FARE, fare_en:NONE_FARE_EN, member_zh:NONE_MEMBER, member_en:NONE_MEMBER_EN, note_zh:"K-Bike已退場，目前以民間租車為主，不假造資料", note_en:"K-Bike has been discontinued; mainly private rentals now; no data is fabricated", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:0, base_electric:0 },
    County { code:"LienchiangCounty", zh:"連江縣", en:"Lienchiang County", dataset:"", system_zh:"無公共自行車系統", system_en:"No public bike system", access:&["official_site"], official_name_zh:"連江縣政府", official_name_en:"Lienchiang County Government", official_url:"https://www.matsu.gov.tw/", fare_zh:NONE_FARE, fare_en:NONE_FARE_EN, member_zh:NONE_MEMBER, member_en:NONE_MEMBER_EN, note_zh:"目前無公共自行車站點，不假造資料", note_en:"No public bike stations at present; no data is fabricated", subsidy_minutes:0, subsidy_general:0, subsidy_electric:0, base_general:0, base_electric:0 },
];

fn county_by_dataset(dataset: &str) -> Option<&'static County> {
    let code = dataset.strip_suffix("Open").unwrap_or(dataset);
    COUNTIES.iter().find(|c| c.code == code)
}

#[derive(Clone, Serialize, Deserialize, Debug)]
struct Station {
    id: String,
    name_zh: String,
    name_en: String,
    district_zh: String,
    district_en: String,
    address_zh: String,
    address_en: String,
    lat: f64,
    lon: f64,
    capacity: Option<i64>,
    rent_bikes: Option<i64>,
    return_docks: Option<i64>,
    general_bikes: Option<i64>,
    electric_bikes: Option<i64>,
    active: bool,
    updated_at: String,
}

#[derive(Clone)]
struct Dataset {
    city: String,
    stations: Vec<Station>,
    fetched_at: Instant,
    source_zh: String,
    source_en: String,
    error: Option<String>,
}

#[derive(Clone)]
struct App {
    cache: Arc<Mutex<HashMap<String, Dataset>>>,
    tokens: Arc<Mutex<HashMap<String, (String, Instant)>>>,
    geocode_cache: Arc<Mutex<HashMap<String, (Value, Instant)>>>,
    push_subs: Arc<Mutex<Vec<PushSubscription>>>,
}

fn now_epoch() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

fn normalize(s: &str) -> String {
    s.replace('臺', "台").to_lowercase()
}

// ---------- upstream fetch via curl (credentials via stdin config only) ----------
fn curl_config_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

async fn curl_fetch(url: &str, headers: &[(&str, &str)], post_data: Option<&str>, timeout_secs: u64) -> Result<(u16, Vec<u8>), String> {
    let mut cfg = String::new();
    cfg.push_str("silent\nshow-error\nlocation\n");
    cfg.push_str(&format!("max-time = {}\n", timeout_secs));
    cfg.push_str(&format!("user-agent = \"{}\"\n", curl_config_escape(APP_UA)));
    cfg.push_str("write-out = \"\\n__HTTP_STATUS__:%{http_code}\"\n");
    for (k, v) in headers {
        cfg.push_str(&format!("header = \"{}: {}\"\n", curl_config_escape(k), curl_config_escape(v)));
    }
    if let Some(data) = post_data {
        cfg.push_str(&format!("data = \"{}\"\n", curl_config_escape(data)));
    }
    cfg.push_str(&format!("url = \"{}\"\n", curl_config_escape(url)));
    let mut child = tokio::process::Command::new("curl")
        .args(["-K", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    {
        use tokio::io::AsyncWriteExt;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(cfg.as_bytes()).await;
        }
    }
    let out = child.wait_with_output().await.map_err(|e| format!("curl wait failed: {e}"))?;
    let mut body = out.stdout;
    let marker = b"\n__HTTP_STATUS__:";
    let mut status: u16 = 0;
    if let Some(pos) = body.windows(marker.len()).rposition(|w| w == marker) {
        status = String::from_utf8_lossy(&body[pos + marker.len()..]).trim().parse().unwrap_or(0);
        body.truncate(pos);
    }
    if body.is_empty() && status == 0 {
        return Err(format!("upstream empty response (curl exit {:?}): {}", out.status.code(), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok((status, body))
}

async fn curl_json(url: &str, headers: &[(&str, &str)]) -> Result<Value, String> {
    let (status, body) = curl_fetch(url, headers, None, 60).await?;
    if status != 200 {
        let text = String::from_utf8_lossy(&body);
        let hint = if status == 429 || status == 401 {
            " (TDX guest quota may be exhausted; supply your own TDX Client Id/Secret)"
        } else { "" };
        return Err(format!("upstream HTTP {status}{hint}: {}", text.chars().take(200).collect::<String>()));
    }
    serde_json::from_slice(&body).map_err(|e| format!("upstream json parse: {e}"))
}

fn v_str(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
fn v_f64(v: &Value, key: &str) -> f64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}
fn v_i64_opt(v: &Value, key: &str) -> Option<i64> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok().or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64)),
        _ => None,
    }
}
fn strip_yb_prefix(s: &str) -> String {
    s.strip_prefix("YouBike2.0_").or_else(|| s.strip_prefix("YouBike2.0")).unwrap_or(s).trim().to_string()
}

// ---------- keyless city open-data parsers ----------
fn parse_taipei(v: &Value) -> Vec<Station> {
    let Some(arr) = v.as_array() else { return vec![] };
    arr.iter().map(|s| Station {
        id: v_str(s, "sno"),
        name_zh: strip_yb_prefix(&v_str(s, "sna")),
        name_en: strip_yb_prefix(&v_str(s, "snaen")),
        district_zh: v_str(s, "sarea"),
        district_en: v_str(s, "sareaen"),
        address_zh: v_str(s, "ar"),
        address_en: v_str(s, "aren"),
        lat: v_f64(s, "latitude"),
        lon: v_f64(s, "longitude"),
        capacity: v_i64_opt(s, "Quantity").or_else(|| v_i64_opt(s, "quantity")),
        rent_bikes: v_i64_opt(s, "available_rent_bikes"),
        return_docks: v_i64_opt(s, "available_return_bikes"),
        general_bikes: None, // Taipei feed has no e-bike detail; never fabricate
        electric_bikes: None,
        active: v_str(s, "act") == "1",
        updated_at: v_str(s, "mday"),
    }).filter(|s| s.lat != 0.0 && s.lon != 0.0).collect()
}

fn parse_new_taipei(v: &Value) -> Vec<Station> {
    let Some(arr) = v.as_array() else { return vec![] };
    arr.iter().map(|s| Station {
        id: v_str(s, "sno"),
        name_zh: strip_yb_prefix(&v_str(s, "sna")),
        name_en: strip_yb_prefix(&v_str(s, "snaen")),
        district_zh: v_str(s, "sarea"),
        district_en: v_str(s, "sareaen"),
        address_zh: v_str(s, "ar"),
        address_en: v_str(s, "aren"),
        lat: v_f64(s, "lat"),
        lon: v_f64(s, "lng"),
        capacity: v_i64_opt(s, "tot_quantity"),
        rent_bikes: v_i64_opt(s, "sbi_quantity"),
        return_docks: v_i64_opt(s, "bemp"),
        general_bikes: v_i64_opt(s, "yb2_quantity"),
        electric_bikes: v_i64_opt(s, "eyb_quantity"),
        active: v_str(s, "act") == "1",
        updated_at: v_str(s, "mday"),
    }).filter(|s| s.lat != 0.0 && s.lon != 0.0).collect()
}

fn parse_taoyuan(v: &Value) -> Vec<Station> {
    let Some(arr) = v.as_array() else { return vec![] };
    arr.iter().map(|s| {
        let (mut general, mut electric) = (None, None);
        if let Ok(detail) = serde_json::from_str::<Value>(&v_str(s, "sbi_detail")) {
            general = v_i64_opt(&detail, "yb2");
            electric = v_i64_opt(&detail, "eyb");
        }
        Station {
            id: v_str(s, "sno"),
            name_zh: strip_yb_prefix(&v_str(s, "sna")),
            name_en: strip_yb_prefix(&v_str(s, "snaen")),
            district_zh: v_str(s, "sarea"),
            district_en: v_str(s, "sareaen"),
            address_zh: v_str(s, "ar"),
            address_en: v_str(s, "aren"),
            lat: v_f64(s, "lat"),
            lon: v_f64(s, "lng"),
            capacity: v_i64_opt(s, "tot"),
            rent_bikes: v_i64_opt(s, "sbi"),
            return_docks: v_i64_opt(s, "bemp"),
            general_bikes: general,
            electric_bikes: electric,
            active: v_str(s, "act") == "1",
            updated_at: v_str(s, "mday"),
        }
    }).filter(|s| s.lat != 0.0 && s.lon != 0.0).collect()
}

// ---------- TDX (user-supplied key, never stored) ----------
fn tdx_credentials(headers: &HeaderMap) -> (String, String) {
    let id = headers.get("x-tdx-client-id").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    let secret = headers.get("x-tdx-client-secret").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    if !id.is_empty() && !secret.is_empty() {
        return (id, secret);
    }
    (
        std::env::var("TDX_CLIENT_ID").unwrap_or_default().trim().to_string(),
        std::env::var("TDX_CLIENT_SECRET").unwrap_or_default().trim().to_string(),
    )
}

async fn tdx_token(app: &App, id: &str, secret: &str) -> Result<String, String> {
    {
        let cache = app.tokens.lock().unwrap();
        if let Some((tok, at)) = cache.get(id) {
            if at.elapsed() < Duration::from_secs(3600) {
                return Ok(tok.clone());
            }
        }
    }
    let body = format!(
        "grant_type=client_credentials&client_id={}&client_secret={}",
        url_encode(id), url_encode(secret)
    );
    let (status, resp) = curl_fetch(TDX_TOKEN_URL, &[("Content-Type", "application/x-www-form-urlencoded")], Some(&body), 30).await?;
    if status != 200 {
        return Err(format!("TDX token HTTP {status}"));
    }
    let v: Value = serde_json::from_slice(&resp).map_err(|e| format!("TDX token json: {e}"))?;
    let tok = v_str(&v, "access_token");
    if tok.is_empty() {
        return Err("TDX token response has no access_token".to_string());
    }
    app.tokens.lock().unwrap().insert(id.to_string(), (tok.clone(), Instant::now()));
    Ok(tok)
}

fn url_encode(s: &str) -> String {
    tw_data_utils::url_encode(s)
}

async fn tdx_get(app: &App, headers: &HeaderMap, path: &str) -> Result<Value, String> {
    let (id, secret) = tdx_credentials(headers);
    let url = format!("{TDX_BASE}{path}");
    if id.is_empty() || secret.is_empty() {
        // Guest mode: tiny quota, honest error when exhausted.
        return curl_json(&url, &[("Accept", "application/json")]).await;
    }
    let tok = tdx_token(app, &id, &secret).await?;
    let auth = format!("Bearer {tok}");
    curl_json(&url, &[("Authorization", &auth), ("Accept", "application/json")]).await
}

fn name_pair(v: &Value, key: &str) -> (String, String) {
    match v.get(key) {
        Some(obj) => (v_str(obj, "Zh_tw"), v_str(obj, "En")),
        None => (String::new(), String::new()),
    }
}

fn parse_tdx(stations: &Value, availability: &Value) -> Vec<Station> {
    let mut avail: HashMap<String, &Value> = HashMap::new();
    if let Some(arr) = availability.as_array() {
        for a in arr {
            avail.insert(v_str(a, "StationUID"), a);
        }
    }
    let Some(arr) = stations.as_array() else { return vec![] };
    arr.iter().map(|s| {
        let uid = v_str(s, "StationUID");
        let (name_zh, name_en) = name_pair(s, "StationName");
        let (addr_zh, addr_en) = name_pair(s, "StationAddress");
        let pos = s.get("StationPosition").cloned().unwrap_or(Value::Null);
        let a = avail.get(&uid).copied();
        let detail = a.and_then(|x| x.get("AvailableRentBikesDetail")).cloned().unwrap_or(Value::Null);
        Station {
            id: if uid.is_empty() { v_str(s, "StationID") } else { uid },
            name_zh: strip_yb_prefix(&name_zh),
            name_en: strip_yb_prefix(&name_en),
            district_zh: String::new(),
            district_en: String::new(),
            address_zh: addr_zh,
            address_en: addr_en,
            lat: v_f64(&pos, "PositionLat"),
            lon: v_f64(&pos, "PositionLon"),
            capacity: v_i64_opt(s, "BikesCapacity"),
            rent_bikes: a.and_then(|x| v_i64_opt(x, "AvailableRentBikes")),
            return_docks: a.and_then(|x| v_i64_opt(x, "AvailableReturnBikes")),
            general_bikes: v_i64_opt(&detail, "GeneralBikes"),
            electric_bikes: v_i64_opt(&detail, "ElectricBikes"),
            active: a.map(|x| v_i64_opt(x, "ServiceStatus") == Some(1)).unwrap_or(false),
            updated_at: a.map(|x| {
                let t = v_str(x, "SrcUpdateTime");
                if t.is_empty() { v_str(x, "UpdateTime") } else { t }
            }).unwrap_or_default(),
        }
    }).filter(|s| s.lat != 0.0 && s.lon != 0.0).collect()
}

async fn fetch_dataset(app: &App, headers: &HeaderMap, city: &str) -> Result<Dataset, String> {
    let (stations, source_zh, source_en): (Vec<Station>, &str, &str) = match city {
        "TaipeiOpen" => (parse_taipei(&curl_json(TAIPEI_URL, &[]).await?), "臺北市資料大平臺 YouBike2.0即時資訊（免金鑰）", "Taipei open data YouBike 2.0 realtime (no key)"),
        "NewTaipeiOpen" => (parse_new_taipei(&curl_json(NEW_TAIPEI_URL, &[]).await?), "新北市資料開放平臺 YouBike2.0即時資訊（免金鑰）", "New Taipei open data YouBike 2.0 realtime (no key)"),
        "TaoyuanOpen" => (parse_taoyuan(&curl_json(TAOYUAN_URL, &[]).await?), "桃園資料開放平台 YouBike2.0即時資訊（免金鑰）", "Taoyuan open data YouBike 2.0 realtime (no key)"),
        _ => {
            if city_meta(city).is_none() {
                return Err(format!("unknown city dataset: {city}"));
            }
            let st = tdx_get(app, headers, &format!("/v2/Bike/Station/City/{city}?$format=JSON")).await?;
            let av = tdx_get(app, headers, &format!("/v2/Bike/Availability/City/{city}?$format=JSON")).await?;
            (parse_tdx(&st, &av), "交通部TDX公共自行車站位＋即時車位（使用者金鑰）", "MOTC TDX bike station + availability (user key)")
        }
    };
    if stations.is_empty() {
        return Err("upstream returned no stations".to_string());
    }
    Ok(Dataset {
        city: city.to_string(),
        stations,
        fetched_at: Instant::now(),
        source_zh: source_zh.to_string(),
        source_en: source_en.to_string(),
        error: None,
    })
}

async fn get_dataset(app: &App, headers: &HeaderMap, city: &str) -> Result<Dataset, String> {
    {
        let cache = app.cache.lock().unwrap();
        if let Some(ds) = cache.get(city) {
            if ds.fetched_at.elapsed() < Duration::from_secs(REALTIME_TTL_SECS) {
                return Ok(ds.clone());
            }
        }
    }
    match fetch_dataset(app, headers, city).await {
        Ok(ds) => {
            app.cache.lock().unwrap().insert(city.to_string(), ds.clone());
            Ok(ds)
        }
        Err(e) => {
            // Keep stale data and flag it; never present failure as "no bikes".
            let mut cache = app.cache.lock().unwrap();
            if let Some(ds) = cache.get_mut(city) {
                ds.error = Some(e);
                return Ok(ds.clone());
            }
            Err(e)
        }
    }
}

fn station_json(s: &Station, distance_m: Option<f64>) -> Value {
    let mut v = serde_json::to_value(s).unwrap_or(Value::Null);
    if let (Some(d), Some(obj)) = (distance_m, v.as_object_mut()) {
        obj.insert("distance_m".to_string(), json!(d.round()));
        obj.insert("walk_minutes".to_string(), json!((d * 1.2 / 80.0 * 10.0).round() / 10.0));
    }
    v
}

fn dataset_meta(ds: &Dataset) -> Value {
    json!({
        "city": ds.city,
        "source_zh": ds.source_zh,
        "source_en": ds.source_en,
        "fetched_seconds_ago": ds.fetched_at.elapsed().as_secs(),
        "stale": ds.error.is_some(),
        "error": ds.error,
        "station_count": ds.stations.len(),
    })
}

fn err_json(status: StatusCode, msg: String) -> Response {
    (status, Json(json!({"error": msg}))).into_response()
}

// ---------- fare estimator (estimate only; operator announcement prevails) ----------
fn fare_estimate(county: &County, minutes: u32, electric: bool) -> Option<Value> {
    if county.dataset.is_empty() {
        return None;
    }
    let blocks = ((minutes.max(1) + 29) / 30) as i64; // partial 30min counts as full
    let is_moovo = county.system_en.starts_with("MOOVO");
    let mut total: i64 = 0;
    for i in 0..blocks {
        let elapsed = i * 30; // start minute of this block
        let rate = if is_moovo {
            if electric { county.base_electric } else { county.base_general }
        } else if electric {
            if elapsed < 120 { county.base_electric } else { county.base_electric * 2 }
        } else if elapsed < 240 {
            county.base_general
        } else if elapsed < 480 {
            county.base_general * 2
        } else {
            county.base_general * 4
        };
        total += rate;
    }
    let subsidy = if county.subsidy_minutes > 0 {
        if electric { county.subsidy_electric } else { county.subsidy_general }
    } else { 0 };
    // Subsidy applies to the first subsidy_minutes window; cap at fare of that window.
    let applied = subsidy.min(total);
    Some(json!({
        "county": county.code,
        "county_zh": county.zh,
        "county_en": county.en,
        "system_zh": county.system_zh,
        "system_en": county.system_en,
        "minutes": minutes,
        "electric": electric,
        "blocks_30min": blocks,
        "fare_before_subsidy_ntd": total,
        "subsidy_ntd": applied,
        "estimated_pay_ntd": (total - applied).max(0),
        "note_zh": "估算：未滿30分鐘以30分鐘計；補助依借車縣市一般會員前段補助，不含市民卡/TPASS/轉乘/單次租車差異與跨區調度費，實際以營運單位公告與扣款為準",
        "note_en": "Estimate: partial 30min counts as full; subsidy is the general-member first-window subsidy of the rental county, excluding citizen-card/TPASS/transfer/single-rental differences and cross-area dispatch fees. Operator announcements and actual charges prevail",
    }))
}

// ---------- API handlers ----------
#[derive(Deserialize)]
struct CityQuery {
    city: Option<String>,
    q: Option<String>,
    district: Option<String>,
    only_rent: Option<String>,
    only_return: Option<String>,
    only_electric: Option<String>,
    limit: Option<usize>,
    lat: Option<f64>,
    lon: Option<f64>,
    radius: Option<f64>,
    id: Option<String>,
    minutes: Option<u32>,
    electric: Option<String>,
    county: Option<String>,
}

fn city_of(q: &CityQuery) -> String {
    q.city.clone().unwrap_or_else(|| "TaipeiOpen".to_string())
}
fn truthy(v: &Option<String>) -> bool {
    matches!(v.as_deref(), Some("1") | Some("true") | Some("yes"))
}

async fn health() -> Json<Value> {
    Json(json!({"ok": true, "service": "taiwan-bike-info", "version": env!("CARGO_PKG_VERSION"), "port": 8922, "pwa": true, "push_enabled": vapid_public_key().is_some()}))
}

async fn cities_api() -> Json<Value> {
    Json(json!({
        "cities": CITIES.iter().map(|c| json!({
            "code": c.0, "name_zh": c.1, "name_en": c.2, "lat": c.3, "lon": c.4, "keyless": c.5
        })).collect::<Vec<_>>()
    }))
}

async fn directory_api() -> Json<Value> {
    Json(json!({
        "counties": COUNTIES.iter().map(|c| json!({
            "code": c.code, "name_zh": c.zh, "name_en": c.en, "dataset": c.dataset,
            "system_zh": c.system_zh, "system_en": c.system_en, "access": c.access,
            "official_name_zh": c.official_name_zh, "official_name_en": c.official_name_en,
            "official_url": c.official_url, "fare_zh": c.fare_zh, "fare_en": c.fare_en,
            "member_zh": c.member_zh, "member_en": c.member_en,
            "note_zh": c.note_zh, "note_en": c.note_en,
        })).collect::<Vec<_>>(),
        "access_labels": {
            "keyless_realtime": {"zh": "免金鑰即時串接", "en": "Keyless realtime integration"},
            "tdx_key": {"zh": "需TDX金鑰（自填不儲存）", "en": "TDX key required (user-supplied, never stored)"},
            "official_site": {"zh": "官方網站查詢", "en": "Official website"}
        }
    }))
}

async fn sources_api() -> Json<Value> {
    Json(json!({
        "sources": [
            {"id":"taipei-open","name_zh":"臺北市YouBike2.0即時資訊（臺北市資料大平臺）","name_en":"Taipei YouBike 2.0 realtime (Taipei open data)","url":TAIPEI_URL,"key":"none","verified":"2026-12-25 HTTP 200, 1,836 stations; no e-bike detail field"},
            {"id":"new-taipei-open","name_zh":"新北市YouBike2.0即時資訊（新北市資料開放平臺）","name_en":"New Taipei YouBike 2.0 realtime (New Taipei open data)","url":NEW_TAIPEI_URL,"key":"none","verified":"2026-12-25 HTTP 200, 1,644 stations; yb2/eyb detail included"},
            {"id":"taoyuan-open","name_zh":"桃園市YouBike2.0即時資訊（桃園資料開放平台）","name_en":"Taoyuan YouBike 2.0 realtime (Taoyuan open data)","url":TAOYUAN_URL,"key":"none","verified":"2026-12-25 HTTP 200, 767 stations with limit=2000; sbi_detail yb2/eyb included"},
            {"id":"taichung-open","name_zh":"臺中市公共自行車開放資料（舊資源）","name_en":"Taichung public bike open data (legacy resource)","url":"https://newdatacenter.taichung.gov.tw/","key":"none","verified":"2026-12-25 legacy resource id returned success=false with no data; Taichung uses the TDX key path here"},
            {"id":"tdx","name_zh":"交通部TDX公共自行車站位＋即時車位（16縣市）","name_en":"MOTC TDX bike station + availability (16 counties)","url":"https://tdx.transportdata.tw/","key":"user-supplied Client Id/Secret, never stored","verified":"2026-12-25 guest mode returned HTTP 429 (quota exhausted); user key path implemented per TDX Bike API"},
            {"id":"nominatim","name_zh":"OpenStreetMap Nominatim地址定位","name_en":"OpenStreetMap Nominatim geocoding","url":"https://nominatim.openstreetmap.org/","key":"none","verified":"Landmarks/station names resolve; house-number addresses often return nothing"}
        ],
        "disclaimer_zh":"非官方發布。可借車輛與可還空位以營運單位即時資料為準；費率估算不含身分優惠與跨區調度費。未公開文件化API不串接。",
        "disclaimer_en":"Unofficial. Bike/dock availability follows operator realtime data; fare estimates exclude identity discounts and cross-area dispatch fees. Undocumented APIs are not integrated."
    }))
}

async fn summary_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = city_of(&q);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let rent: i64 = ds.stations.iter().filter_map(|s| s.rent_bikes).sum();
            let docks: i64 = ds.stations.iter().filter_map(|s| s.return_docks).sum();
            let electric: i64 = ds.stations.iter().filter_map(|s| s.electric_bikes).sum();
            let has_electric_detail = ds.stations.iter().any(|s| s.electric_bikes.is_some());
            let active = ds.stations.iter().filter(|s| s.active).count();
            let with_bikes = ds.stations.iter().filter(|s| s.rent_bikes.unwrap_or(0) > 0).count();
            let with_docks = ds.stations.iter().filter(|s| s.return_docks.unwrap_or(0) > 0).count();
            let mut districts: Vec<String> = ds.stations.iter().map(|s| s.district_zh.clone()).filter(|d| !d.is_empty()).collect();
            districts.sort(); districts.dedup();
            let mut districts_en: Vec<String> = ds.stations.iter().map(|s| s.district_en.clone()).filter(|d| !d.is_empty()).collect();
            districts_en.sort(); districts_en.dedup();
            Json(json!({
                "meta": dataset_meta(&ds),
                "stations": ds.stations.len(), "active_stations": active,
                "total_rent_bikes": rent, "total_return_docks": docks,
                "total_electric_bikes": if has_electric_detail { json!(electric) } else { Value::Null },
                "stations_with_bikes": with_bikes, "stations_with_docks": with_docks,
                "districts_zh": districts, "districts_en": districts_en,
                "county": county_by_dataset(&city).map(|c| json!({
                    "code": c.code, "name_zh": c.zh, "name_en": c.en,
                    "system_zh": c.system_zh, "system_en": c.system_en,
                    "fare_zh": c.fare_zh, "fare_en": c.fare_en,
                    "member_zh": c.member_zh, "member_en": c.member_en,
                    "note_zh": c.note_zh, "note_en": c.note_en,
                    "official_url": c.official_url
                }))
            })).into_response()
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

async fn stations_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = city_of(&q);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let needle = normalize(q.q.as_deref().unwrap_or(""));
            let district = q.district.clone().unwrap_or_default();
            let limit = q.limit.unwrap_or(500).min(5000);
            let filtered: Vec<&Station> = ds.stations.iter().filter(|s| {
                if !needle.is_empty() {
                    let hay = normalize(&format!("{} {} {} {} {}", s.name_zh, s.name_en, s.address_zh, s.address_en, s.district_zh));
                    if !hay.contains(&needle) { return false; }
                }
                if !district.is_empty() && s.district_zh != district && s.district_en != district { return false; }
                if truthy(&q.only_rent) && s.rent_bikes.unwrap_or(0) <= 0 { return false; }
                if truthy(&q.only_return) && s.return_docks.unwrap_or(0) <= 0 { return false; }
                if truthy(&q.only_electric) && s.electric_bikes.unwrap_or(0) <= 0 { return false; }
                true
            }).collect();
            let total = filtered.len();
            Json(json!({
                "meta": dataset_meta(&ds), "total": total,
                "stations": filtered.iter().take(limit).map(|s| station_json(s, None)).collect::<Vec<_>>()
            })).into_response()
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

async fn station_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = city_of(&q);
    let id = q.id.clone().unwrap_or_default();
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => match ds.stations.iter().find(|s| s.id == id) {
            Some(s) => Json(json!({"meta": dataset_meta(&ds), "station": station_json(s, None)})).into_response(),
            None => err_json(StatusCode::NOT_FOUND, format!("station not found: {id}")),
        },
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

fn nearby_list(ds: &Dataset, lat: f64, lon: f64, radius: f64, limit: usize) -> Vec<Value> {
    let mut v: Vec<(f64, &Station)> = ds.stations.iter()
        .map(|s| (haversine_m(lat, lon, s.lat, s.lon), s))
        .filter(|(d, _)| *d <= radius)
        .collect();
    v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    v.iter().take(limit).map(|(d, s)| station_json(s, Some(*d))).collect()
}

async fn nearby_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = city_of(&q);
    let (Some(lat), Some(lon)) = (q.lat, q.lon) else {
        return err_json(StatusCode::BAD_REQUEST, "lat and lon are required".to_string());
    };
    let radius = q.radius.unwrap_or(800.0).clamp(50.0, 20000.0);
    let limit = q.limit.unwrap_or(30).min(200);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => Json(json!({
            "meta": dataset_meta(&ds), "center": {"lat": lat, "lon": lon}, "radius_m": radius,
            "stations": nearby_list(&ds, lat, lon, radius, limit)
        })).into_response(),
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

async fn geocode(app: &App, city: &str, query: &str) -> Result<Value, String> {
    // Station-name match first (works offline of Nominatim quota).
    let mut candidates: Vec<Value> = vec![];
    if let Ok(ds) = get_dataset(app, &HeaderMap::new(), city).await {
        let needle = normalize(query);
        for s in ds.stations.iter().filter(|s| normalize(&s.name_zh).contains(&needle) || normalize(&s.name_en).contains(&needle)).take(5) {
            candidates.push(json!({"label_zh": s.name_zh, "label_en": s.name_en, "lat": s.lat, "lon": s.lon, "source": "station"}));
        }
    }
    let cache_key = normalize(query);
    {
        let cache = app.geocode_cache.lock().unwrap();
        if let Some((v, at)) = cache.get(&cache_key) {
            if at.elapsed() < Duration::from_secs(86400) {
                let mut out = v.clone();
                if let Some(arr) = out.get_mut("candidates").and_then(|c| c.as_array_mut()) {
                    let mut merged = candidates.clone();
                    merged.extend(arr.iter().cloned());
                    *arr = merged;
                }
                return Ok(out);
            }
        }
    }
    let url = format!(
        "https://nominatim.openstreetmap.org/search?format=jsonv2&limit=5&countrycodes=tw&q={}",
        url_encode(query)
    );
    let mut error: Option<String> = None;
    match curl_json(&url, &[("Accept", "application/json")]).await {
        Ok(v) => {
            if let Some(arr) = v.as_array() {
                for item in arr {
                    let lat: f64 = v_str(item, "lat").parse().unwrap_or(0.0);
                    let lon: f64 = v_str(item, "lon").parse().unwrap_or(0.0);
                    if lat != 0.0 && lon != 0.0 {
                        candidates.push(json!({
                            "label_zh": v_str(item, "display_name"), "label_en": v_str(item, "display_name"),
                            "lat": lat, "lon": lon, "source": "nominatim"
                        }));
                    }
                }
            }
        }
        Err(e) => error = Some(e),
    }
    let out = json!({"query": query, "candidates": candidates, "error": error,
        "note_zh": "門牌地址常查無結果，請改用地標、站名或地圖點選",
        "note_en": "House-number addresses often return nothing; try a landmark, station name, or map click"});
    app.geocode_cache.lock().unwrap().insert(cache_key, (out.clone(), Instant::now()));
    Ok(out)
}

async fn geocode_api(State(app): State<App>, Query(q): Query<CityQuery>) -> Response {
    let city = city_of(&q);
    let query = q.q.clone().unwrap_or_default();
    if query.trim().is_empty() {
        return err_json(StatusCode::BAD_REQUEST, "q is required".to_string());
    }
    match geocode(&app, &city, &query).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

/// Address/landmark -> geocode -> nearby stations with live bikes/docks.
async fn nearby_address_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = city_of(&q);
    let query = q.q.clone().unwrap_or_default();
    if query.trim().is_empty() {
        return err_json(StatusCode::BAD_REQUEST, "q (address or landmark) is required".to_string());
    }
    let radius = q.radius.unwrap_or(800.0).clamp(50.0, 20000.0);
    let limit = q.limit.unwrap_or(20).min(200);
    let geo = match geocode(&app, &city, &query).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, e),
    };
    let first = geo.get("candidates").and_then(|c| c.as_array()).and_then(|a| a.first()).cloned();
    let Some(first) = first else {
        return Json(json!({"query": query, "geocode": geo, "stations": [],
            "error": "address not found; try a landmark, station name, or map click"})).into_response();
    };
    let lat = first.get("lat").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let lon = first.get("lon").and_then(|v| v.as_f64()).unwrap_or(0.0);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => Json(json!({
            "meta": dataset_meta(&ds), "query": query, "geocode": geo,
            "center": {"lat": lat, "lon": lon, "label_zh": first.get("label_zh"), "label_en": first.get("label_en")},
            "radius_m": radius,
            "stations": nearby_list(&ds, lat, lon, radius, limit)
        })).into_response(),
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

async fn fare_api(Query(q): Query<CityQuery>) -> Response {
    let code = q.county.clone().or_else(|| q.city.clone()).unwrap_or_else(|| "Taipei".to_string());
    let code = code.strip_suffix("Open").unwrap_or(&code).to_string();
    let Some(county) = COUNTIES.iter().find(|c| c.code == code) else {
        return err_json(StatusCode::NOT_FOUND, format!("unknown county: {code}"));
    };
    let minutes = q.minutes.unwrap_or(30).clamp(1, 10080);
    match fare_estimate(county, minutes, truthy(&q.electric)) {
        Some(v) => Json(v).into_response(),
        None => Json(json!({
            "county": county.code, "county_zh": county.zh, "county_en": county.en,
            "system_zh": county.system_zh, "system_en": county.system_en,
            "estimated_pay_ntd": Value::Null,
            "note_zh": county.note_zh, "note_en": county.note_en,
            "official_url": county.official_url
        })).into_response(),
    }
}

#[derive(Deserialize)]
struct TdxCheckBody {
    client_id: Option<String>,
    client_secret: Option<String>,
}

async fn tdx_check_api(State(app): State<App>, headers: HeaderMap, body: Option<Json<TdxCheckBody>>) -> Response {
    let (mut id, mut secret) = tdx_credentials(&headers);
    if let Some(Json(b)) = body {
        if let Some(v) = b.client_id { if !v.trim().is_empty() { id = v.trim().to_string(); } }
        if let Some(v) = b.client_secret { if !v.trim().is_empty() { secret = v.trim().to_string(); } }
    }
    if id.is_empty() || secret.is_empty() {
        return Json(json!({"ok": false, "mode": "guest",
            "note_zh": "未填金鑰：訪客模式配額極低，超限回429/401；申請金鑰 https://tdx.transportdata.tw/",
            "note_en": "No key supplied: guest quota is tiny and returns 429/401 when exhausted; apply at https://tdx.transportdata.tw/"})).into_response();
    }
    match tdx_token(&app, &id, &secret).await {
        Ok(_) => Json(json!({"ok": true, "mode": "user_key",
            "note_zh": "金鑰驗證成功（token只快取於記憶體，不儲存）",
            "note_en": "Key verified (token cached in memory only, never stored)"})).into_response(),
        Err(e) => Json(json!({"ok": false, "mode": "user_key", "error": e})).into_response(),
    }
}

async fn export_geojson(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = city_of(&q);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let features: Vec<Value> = ds.stations.iter().map(|s| json!({
                "type": "Feature",
                "geometry": {"type": "Point", "coordinates": [s.lon, s.lat]},
                "properties": station_json(s, None)
            })).collect();
            let body = json!({"type": "FeatureCollection", "features": features}).to_string();
            ([(header::CONTENT_TYPE, "application/geo+json")], body).into_response()
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

async fn export_csv(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = city_of(&q);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let mut out = String::from("id,name_zh,name_en,district_zh,address_zh,lat,lon,capacity,rent_bikes,return_docks,general_bikes,electric_bikes,active,updated_at\n");
            for s in &ds.stations {
                let esc = |t: &str| format!("\"{}\"", t.replace('"', "\"\""));
                out.push_str(&format!("{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    esc(&s.id), esc(&s.name_zh), esc(&s.name_en), esc(&s.district_zh), esc(&s.address_zh),
                    s.lat, s.lon,
                    s.capacity.map(|v| v.to_string()).unwrap_or_default(),
                    s.rent_bikes.map(|v| v.to_string()).unwrap_or_default(),
                    s.return_docks.map(|v| v.to_string()).unwrap_or_default(),
                    s.general_bikes.map(|v| v.to_string()).unwrap_or_default(),
                    s.electric_bikes.map(|v| v.to_string()).unwrap_or_default(),
                    s.active, esc(&s.updated_at)));
            }
            ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], out).into_response()
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e),
    }
}

// ---- v1.2.0 PWA offline + Web Push framework ----
// Manifest / service worker / offline page / icons are embedded so the
// single binary stays self-contained. The service worker precaches the
// app shell and serves same-origin API GETs stale-while-revalidate;
// cross-origin map tiles/CDN are network-only (offline map may be blank).
// Cached bike/dock counts may be stale; cannot-judge is never shown as
// bikes or docks being available.
// Web Push: the VAPID *public* key comes from VAPID_PUBLIC_KEY only.
// When unset, push is honestly reported as cannot_judge / not enabled
// and subscriptions are refused (never a faked success). When set,
// subscriptions are stored locally only; this service never sends a
// push itself (no VAPID private key is read or held here).

#[derive(Clone, Serialize, Deserialize, Default)]
struct PushKeys {
    p256dh: String,
    auth: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct PushSubscription {
    endpoint: String,
    #[serde(default, rename = "expirationTime")]
    expiration_time: Option<Value>,
    keys: PushKeys,
}

fn vapid_public_key() -> Option<String> {
    std::env::var("VAPID_PUBLIC_KEY")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn data_dir() -> std::path::PathBuf {
    if let Ok(d) = std::env::var("DATA_DIR") {
        return d.into();
    }
    let exe = std::env::current_exe().unwrap_or_default();
    if let Some(p) = exe.parent().and_then(|p| p.parent()) {
        let d = p.join("data");
        if d.is_dir() {
            return d;
        }
    }
    "data".into()
}

fn push_subs_path() -> std::path::PathBuf {
    data_dir().join("push_subscriptions.json")
}

fn load_push_subs() -> Vec<PushSubscription> {
    std::fs::read(push_subs_path())
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<PushSubscription>>(&b).ok())
        .unwrap_or_default()
}

fn save_push_subs(subs: &[PushSubscription]) -> bool {
    // Local file only (gitignored); endpoints/keys are never logged or
    // returned by any endpoint.
    if std::fs::create_dir_all(data_dir()).is_err() {
        return false;
    }
    let Ok(bytes) = serde_json::to_vec(subs) else { return false };
    let tmp = data_dir().join("push_subscriptions.json.tmp");
    if std::fs::write(&tmp, &bytes).is_err() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, push_subs_path()).is_ok()
}

/// Validate a browser PushSubscription shape. Pure function for tests.
/// Push endpoints are https URLs issued by the browser push service;
/// anything else is refused rather than stored.
fn validate_subscription(sub: &PushSubscription) -> Result<(), &'static str> {
    if !sub.endpoint.starts_with("https://") || sub.endpoint.len() > 2048 {
        return Err("endpoint must be an https URL");
    }
    if sub.keys.p256dh.is_empty() || sub.keys.p256dh.len() > 512 {
        return Err("keys.p256dh missing or too long");
    }
    if sub.keys.auth.is_empty() || sub.keys.auth.len() > 256 {
        return Err("keys.auth missing or too long");
    }
    Ok(())
}

fn push_status_json(app: &App) -> Value {
    let key = vapid_public_key();
    let enabled = key.is_some();
    json!({
        "enabled": enabled,
        "status": if enabled { "enabled" } else { "cannot_judge" },
        "vapid_public_key": key,
        "subscriptions": app.push_subs.lock().unwrap().len(),
        "push_sent": false,
        "note_zh": if enabled {
            "推播訂閱已啟用：訂閱僅儲存於本機，本服務不主動外送推播。"
        } else {
            "推播未啟用（cannot_judge）：伺服器未設定 VAPID_PUBLIC_KEY，無法訂閱，也不會假造推播成功。"
        },
        "note_en": if enabled {
            "Push subscription is enabled: subscriptions are stored locally only; this service does not send pushes itself."
        } else {
            "Push is not enabled (cannot_judge): VAPID_PUBLIC_KEY is not set on the server, so subscribing is unavailable and no push success is faked."
        },
    })
}

async fn push_status(State(app): State<App>) -> Json<Value> {
    Json(push_status_json(&app))
}

async fn push_subscribe(State(app): State<App>, Json(sub): Json<PushSubscription>) -> Response {
    if vapid_public_key().is_none() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "ok": false, "status": "cannot_judge", "stored": false,
                "push_sent": false,
                "error_zh": "推播未啟用：未設定 VAPID_PUBLIC_KEY，訂閱未儲存。",
                "error_en": "Push not enabled: VAPID_PUBLIC_KEY is not set; subscription not stored."
            })),
        )
            .into_response();
    }
    if let Err(e) = validate_subscription(&sub) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "status": "invalid", "stored": false,
                        "push_sent": false, "error_en": e})),
        )
            .into_response();
    }
    let mut subs = app.push_subs.lock().unwrap();
    if let Some(existing) = subs.iter_mut().find(|s| s.endpoint == sub.endpoint) {
        *existing = sub;
    } else {
        subs.push(sub);
    }
    let count = subs.len();
    let saved = save_push_subs(&subs);
    (
        if saved { StatusCode::OK } else { StatusCode::INTERNAL_SERVER_ERROR },
        Json(json!({
            "ok": saved, "status": if saved { "stored" } else { "cannot_judge" },
            "stored": saved, "subscriptions": count, "push_sent": false,
            "note_zh": "訂閱已儲存於本機；本服務不外送推播，未寄送任何通知。",
            "note_en": "Subscription stored locally; this service sends no pushes and no notification was sent."
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
struct PushUnsubscribe {
    endpoint: String,
}

async fn push_unsubscribe(State(app): State<App>, Json(body): Json<PushUnsubscribe>) -> Json<Value> {
    let mut subs = app.push_subs.lock().unwrap();
    let before = subs.len();
    subs.retain(|s| s.endpoint != body.endpoint);
    let removed = before - subs.len();
    let saved = save_push_subs(&subs);
    Json(json!({"ok": saved, "removed": removed, "subscriptions": subs.len(),
                "push_sent": false}))
}

async fn manifest() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "application/manifest+json; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        include_str!("manifest.webmanifest"),
    )
}

async fn service_worker() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "application/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
            (axum::http::HeaderName::from_static("service-worker-allowed"), "/"),
        ],
        include_str!("sw.js"),
    )
}

async fn offline_page() -> Html<&'static str> {
    Html(include_str!("offline.html"))
}

async fn icon_192() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/png"),
      (header::CACHE_CONTROL, "public, max-age=86400")],
     include_bytes!("icons/icon-192.png").as_slice())
}
async fn icon_512() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/png"),
      (header::CACHE_CONTROL, "public, max-age=86400")],
     include_bytes!("icons/icon-512.png").as_slice())
}
async fn icon_maskable_512() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/png"),
      (header::CACHE_CONTROL, "public, max-age=86400")],
     include_bytes!("icons/icon-maskable-512.png").as_slice())
}
async fn apple_touch_icon() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/png"),
      (header::CACHE_CONTROL, "public, max-age=86400")],
     include_bytes!("icons/apple-touch-icon.png").as_slice())
}

// ---------- idle exit + socket activation ----------


// ---- Batch B flagship rollout: local AI gate + evidence + PMTiles info ----
fn ai_gate_b() -> &'static std::sync::atomic::AtomicBool {
    static GATE: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    GATE.get_or_init(|| std::sync::atomic::AtomicBool::new(
        std::env::var("AI_ENABLED").map(|v| v.trim() != "0").unwrap_or(true)))
}
fn ai_enabled_b() -> bool { ai_gate_b().load(std::sync::atomic::Ordering::Relaxed) }
async fn ai_status_h() -> axum::Json<serde_json::Value> {
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_start_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(true, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_stop_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(false, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(false, "127.0.0.1:11434"))
}
async fn ai_task_h(axum::Json(req): axum::Json<serde_json::Value>) -> axum::Json<serde_json::Value> {
    let enabled = ai_enabled_b();
    axum::Json(tokio::task::spawn_blocking(move || {
        ai_feature::run_task(enabled, &req, "public bike stations, realtime availability and fees", "127.0.0.1:11434")
    }).await.unwrap_or_else(|_| serde_json::json!({"status":"cannot_judge","cannot_judge":true,"reason":"task_panicked"})))
}
async fn evidence_h() -> axum::Json<serde_json::Value> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0);
    axum::Json(serde_json::json!({
        "service": "taiwan-bike-info",
        "evidence_status": "partial",
        "provenance_zh": "資料來源清單見 README.md 與 docs/API.md；本服務未儲存逐筆來源紀錄，未記錄者為 cannot_judge，不代表安全/正常/合格",
        "provenance_en": "Sources are listed in README.md and docs/API.md; per-record provenance is not stored by this service and unrecorded provenance is cannot_judge, never safe",
        "per_record_provenance": "cannot_judge",
        "ai_status_endpoint": "/api/ai/status",
        "generated_at_unix": now
    }))
}

async fn pmtiles_info_h() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "service": "taiwan-bike-info", "status": "cannot_judge", "judgeable": false,
        "format": "PMTiles v3 (MVT, uncompressed)",
        "reason_zh": "PMTiles v3 writer 已納入 src/pmtiles.rs（含單元測試），但本批尚未將本服務 collection 接上封存產生；回 cannot_judge，絕不回空檔或臆測幾何",
        "reason_en": "PMTiles v3 writer is included (src/pmtiles.rs, unit-tested) but no collection of this service is wired to archive generation in this batch; cannot_judge, never an empty or guessed archive",
        "existing_geo_endpoints": ["/api/export/stations.geojson"],
        "max_zoom_range": [0, 14],
        "languages": ["zh-TW", "en", "ja", "ko", "fr", "de"],
        "i18n_note": "Homepage main copy only in six languages; untranslated content remains zh-TW/en (partial, labelled in UI)"
    }))
}

#[tokio::main]
async fn main() {
    let app_state = App {
        cache: Arc::new(Mutex::new(HashMap::new())),
        tokens: Arc::new(Mutex::new(HashMap::new())),
        geocode_cache: Arc::new(Mutex::new(HashMap::new())),
        push_subs: Arc::new(Mutex::new(load_push_subs())),
    };
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/ai/status", axum::routing::get(ai_status_h))
        .route("/api/ai/start", axum::routing::post(ai_start_h))
        .route("/api/ai/stop", axum::routing::post(ai_stop_h))
        .route("/api/ai/task", axum::routing::post(ai_task_h))
        .route("/api/evidence", axum::routing::get(evidence_h))
        .route("/api/pmtiles", axum::routing::get(pmtiles_info_h))
        .route("/api/health", get(health))
        .route("/api/cities", get(cities_api))
        .route("/api/sources", get(sources_api))
        .route("/api/directory", get(directory_api))
        .route("/api/summary", get(summary_api))
        .route("/api/stations", get(stations_api))
        .route("/api/station", get(station_api))
        .route("/api/nearby", get(nearby_api))
        .route("/api/geocode", get(geocode_api))
        .route("/api/nearby-address", get(nearby_address_api))
        .route("/api/fare-estimate", get(fare_api))
        .route("/api/tdx/check", post(tdx_check_api))
        .route("/api/export/stations.geojson", get(export_geojson))
        .route("/api/export/stations.csv", get(export_csv))
        .route("/manifest.webmanifest", get(manifest))
        .route("/sw.js", get(service_worker))
        .route("/offline.html", get(offline_page))
        .route("/icons/icon-192.png", get(icon_192))
        .route("/icons/icon-512.png", get(icon_512))
        .route("/icons/icon-maskable-512.png", get(icon_maskable_512))
        .route("/icons/apple-touch-icon.png", get(apple_touch_icon))
        .route("/api/push/status", get(push_status))
        .route("/api/push/subscribe", post(push_subscribe))
        .route("/api/push/unsubscribe", post(push_unsubscribe))
        .with_state(app_state)
        ;
    let port: u16 = std::env::var("PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8922);
    let addr = service_core::resolve_bind(std::env::var("BIND_ADDR").ok().as_deref(), None, port);
    println!("taiwan-bike-info listening on http://{addr}");
    let listener = match service_core::runtime::make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    let activity = std::sync::Arc::new(service_core::Activity::new());
    let idle_secs = service_core::idle_secs_from_env();
    let app = service_core::runtime::with_activity_tracking(app, activity.clone());
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(service_core::runtime::shutdown_signal(activity, idle_secs))
        .await { eprintln!("error: server failed: {e }"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_covers_22_counties() {
        assert_eq!(COUNTIES.len(), 22);
        assert_eq!(COUNTIES.iter().filter(|c| !c.dataset.is_empty()).count(), 16);
        assert_eq!(COUNTIES.iter().filter(|c| c.dataset.is_empty()).count(), 6);
        assert_eq!(CITIES.len(), 19); // 3 keyless + 16 TDX
        assert_eq!(CITIES.iter().filter(|c| c.5).count(), 3);
    }

    #[test]
    fn parse_taipei_sample_no_electric_detail() {
        let v = json!([{"sno":"500101001","sna":"YouBike2.0_捷運科技大樓站","sarea":"大安區","mday":"2026-12-25 18:59:04","ar":"復興南路二段235號前","sareaen":"Daan Dist.","snaen":"YouBike2.0_MRT Technology Bldg. Sta.","aren":"No.235, Sec. 2, Fuxing S. Rd.","act":"1","Quantity":28,"available_rent_bikes":16,"latitude":25.02605,"longitude":121.5436,"available_return_bikes":11}]);
        let st = parse_taipei(&v);
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].rent_bikes, Some(16));
        assert_eq!(st[0].return_docks, Some(11));
        assert_eq!(st[0].electric_bikes, None);
        assert_eq!(st[0].name_zh, "捷運科技大樓站");
    }

    #[test]
    fn parse_new_taipei_and_taoyuan_electric() {
        let nt = json!([{"sna":"YouBike2.0_下庄市場","sarea":"八里區","ar":"舊城路21號(前)","snaen":"YouBike2.0_Shia Juang Market","sareaen":"Bali Dist","aren":"No.21","sno":"500201001","tot_quantity":"20","sbi_quantity":"15","mday":"20261225T185904","lat":"25.14678","lng":"121.3999","bemp":"4","act":"1","yb2_quantity":"12","eyb_quantity":"3"}]);
        let st = parse_new_taipei(&nt);
        assert_eq!(st[0].electric_bikes, Some(3));
        assert_eq!(st[0].general_bikes, Some(12));
        let ty = json!([{"sna":"YouBike2.0_君臨公園","sarea":"八德區","ar":"忠勇六街1號","snaen":"YouBike2.0_Junlin Park","sareaen":"Bade Dist.","aren":"No.1","sno":"500301001","tot":"44","sbi":"10","mday":"20261225190004","lat":"24.964524","lng":"121.305469","bemp":"34","act":"1","sbi_detail":"{\"yb2\":\"6\",\"eyb\":\"4\"}"}]);
        let st = parse_taoyuan(&ty);
        assert_eq!(st[0].electric_bikes, Some(4));
        assert_eq!(st[0].return_docks, Some(34));
    }

    #[test]
    fn parse_tdx_merge() {
        let stations = json!([{"StationUID":"TPE5001","StationID":"5001","StationName":{"Zh_tw":"YouBike2.0_測試站","En":"Test Sta."},"StationAddress":{"Zh_tw":"測試路1號","En":"No.1 Test Rd."},"StationPosition":{"PositionLat":25.03,"PositionLon":121.56},"BikesCapacity":30}]);
        let avail = json!([{"StationUID":"TPE5001","ServiceStatus":1,"AvailableRentBikes":7,"AvailableReturnBikes":20,"AvailableRentBikesDetail":{"GeneralBikes":5,"ElectricBikes":2},"SrcUpdateTime":"2026-12-25T19:00:00+08:00"}]);
        let st = parse_tdx(&stations, &avail);
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].rent_bikes, Some(7));
        assert_eq!(st[0].electric_bikes, Some(2));
        assert!(st[0].active);
    }

    #[test]
    fn fare_estimates() {
        let taipei = COUNTIES.iter().find(|c| c.code == "Taipei").unwrap();
        assert_eq!(fare_estimate(taipei, 30, false).unwrap()["estimated_pay_ntd"], 0);
        assert_eq!(fare_estimate(taipei, 31, false).unwrap()["estimated_pay_ntd"], 10);
        assert_eq!(fare_estimate(taipei, 30, true).unwrap()["estimated_pay_ntd"], 20);
        let taoyuan = COUNTIES.iter().find(|c| c.code == "Taoyuan").unwrap();
        assert_eq!(fare_estimate(taoyuan, 60, false).unwrap()["estimated_pay_ntd"], 0);
        assert_eq!(fare_estimate(taoyuan, 90, false).unwrap()["estimated_pay_ntd"], 10);
        let changhua = COUNTIES.iter().find(|c| c.code == "ChanghuaCounty").unwrap();
        assert_eq!(fare_estimate(changhua, 60, false).unwrap()["estimated_pay_ntd"], 15);
        let keelung = COUNTIES.iter().find(|c| c.code == "Keelung").unwrap();
        assert!(fare_estimate(keelung, 30, false).is_none());
        // Long ride progressive: Taipei 5h general = 8*10 + 2*20 - 10 subsidy = 110
        assert_eq!(fare_estimate(taipei, 300, false).unwrap()["estimated_pay_ntd"], 110);
    }

    #[test]
    fn haversine_and_normalize() {
        let d = haversine_m(25.0478, 121.5170, 24.9893, 121.3136);
        assert!(d > 19_000.0 && d < 23_000.0, "d={d}");
        assert_eq!(normalize("臺大"), normalize("台大"));
    }

    #[test]
    fn pwa_assets_and_push_validation() {
        let m: Value = serde_json::from_str(include_str!("manifest.webmanifest")).unwrap();
        assert_eq!(m["display"], "standalone");
        assert_eq!(m["start_url"], "/");
        assert!(m["name"].as_str().unwrap().contains("Taiwan Public Bike"));
        assert!(m["name"].as_str().unwrap().contains("台灣公共自行車"));
        let icons = m["icons"].as_array().unwrap();
        assert!(icons.iter().any(|i| i["sizes"] == "192x192"));
        assert!(icons.iter().any(|i| i["sizes"] == "512x512" && i["purpose"] == "maskable"));
        assert_eq!(&include_bytes!("icons/icon-192.png")[..4], b"\x89PNG");
        assert_eq!(&include_bytes!("icons/icon-512.png")[..4], b"\x89PNG");
        let sw = include_str!("sw.js");
        assert!(sw.contains("staleWhileRevalidate"));
        assert!(sw.contains("/offline.html"));
        assert!(sw.contains("cannot_judge"));
        assert!(include_str!("offline.html").contains("You are offline"));
        let good = PushSubscription {
            endpoint: "https://push.example/sub/1".into(),
            expiration_time: None,
            keys: PushKeys { p256dh: "abc".into(), auth: "def".into() },
        };
        assert!(validate_subscription(&good).is_ok());
        let mut bad = good.clone();
        bad.endpoint = "http://push.example/sub/1".into();
        assert!(validate_subscription(&bad).is_err());
        let mut nokey = good.clone();
        nokey.keys.auth = String::new();
        assert!(validate_subscription(&nokey).is_err());
    }
}
