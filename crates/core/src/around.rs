//! What goes on around: clocks of other cities, sun and moon, the working day, what money is worth.
use crate::date::{Date, DAY};
use crate::voice::plain;

/// When a place puts its clocks forward.
#[derive(Clone, Copy, PartialEq)]
enum Summer {
    Never,
    /// Second Sunday of March to the first of November, at two o'clock there.
    America,
    /// Last Sunday of March to the last of October, at one o'clock UTC.
    Europe,
    /// First Sunday of October to the first of April, at two o'clock standard time.
    Australia,
}
pub struct City {
    pub name: &'static str,
    /// Minutes ahead of UTC in winter.
    base: i64,
    summer: Summer,
}
macro_rules! cities { ($($n:literal $b:literal $s:ident),+ $(,)?) => { &[$(City { name: $n, base: $b, summer: Summer::$s }),+] } }
pub const CITIES: &[City] = cities! {
    "Brasília" -180 Never, "São Paulo" -180 Never, "Rio de Janeiro" -180 Never, "Manaus" -240 Never, "Cuiabá" -240 Never, "Rio Branco" -300 Never, "Fernando de Noronha" -120 Never,
    "Buenos Aires" -180 Never, "Montevidéu" -180 Never, "Bogotá" -300 Never, "Lima" -300 Never, "Cidade do México" -360 Never,
    "Nova York" -300 America, "Miami" -300 America, "Orlando" -300 America, "Toronto" -300 America, "Chicago" -360 America, "Denver" -420 America, "Los Angeles" -480 America, "Las Vegas" -480 America, "São Francisco" -480 America,
    "Lisboa" 0 Europe, "Londres" 0 Europe, "Dublin" 0 Europe, "Madri" 60 Europe, "Barcelona" 60 Europe, "Paris" 60 Europe, "Roma" 60 Europe, "Milão" 60 Europe, "Berlim" 60 Europe, "Amsterdã" 60 Europe, "Zurique" 60 Europe, "Viena" 60 Europe, "Atenas" 120 Europe,
    "Istambul" 180 Never, "Moscou" 180 Never, "Joanesburgo" 120 Never, "Luanda" 60 Never, "Lagos" 60 Never, "Maputo" 120 Never, "Dubai" 240 Never, "Nova Délhi" 330 Never,
    "Bangkok" 420 Never, "Pequim" 480 Never, "Xangai" 480 Never, "Shenzhen" 480 Never, "Hong Kong" 480 Never, "Singapura" 480 Never, "Seul" 540 Never, "Tóquio" 540 Never, "Sydney" 600 Australia,
};
/// The n-th Sunday of a month; 0: the last one.
fn sunday(y: i32, m: u8, n: i64) -> i64 {
    if n == 0 {
        let last = Date::new(y, m, Date::new(y, m, 1).month_len());
        return last.days() - (last.weekday() as i64 + 1) % 7;
    }
    let first = Date::new(y, m, 1);
    first.days() + (6 - first.weekday() as i64) + (n - 1) * 7
}
impl City {
    /// Seconds ahead of UTC at a moment.
    pub fn ahead(&self, utc: i64) -> i64 {
        let base = self.base * 60;
        let y = Date::of(utc + base).y;
        let on = match self.summer {
            Summer::Never => false,
            Summer::America => (sunday(y, 3, 2) * DAY + 7200 - base..sunday(y, 11, 1) * DAY + 3600 - base).contains(&utc),
            Summer::Europe => (sunday(y, 3, 0) * DAY + 3600..sunday(y, 10, 0) * DAY + 3600).contains(&utc),
            Summer::Australia => !(sunday(y, 4, 1) * DAY + 7200 - base..sunday(y, 10, 1) * DAY + 7200 - base).contains(&utc),
        };
        base + if on { 3600 } else { 0 }
    }
}
/// "Lisboa, toquio, nova york" as cities that are known, at most five.
pub fn cities(s: &str) -> Vec<&'static City> {
    s.split([',', ';', '\n']).filter_map(|w| {
        let w = plain(w.trim());
        (w.len() > 2).then(|| CITIES.iter().find(|c| plain(c.name) == w).or_else(|| CITIES.iter().find(|c| plain(c.name).starts_with(&w))))?
    }).take(5).collect()
}

/// How far the moon is from one new moon to the next, 0 to 1.
pub fn moon(utc: i64) -> f32 {
    // A new moon: 6 January 2000, 18:14.
    ((utc - 947_182_440) as f64 / 86_400.0 / 29.530_588_853).rem_euclid(1.0) as f32
}
/// How much of it is lit.
pub fn lit(phase: f32) -> f32 {
    (1.0 - (phase * std::f32::consts::TAU).cos()) / 2.0
}
pub fn moon_name(phase: f32) -> &'static str {
    match (phase * 8.0 + 0.5) as u32 % 8 {
        0 => "Lua nova",
        1 | 3 => "Lua crescente",
        2 => "Quarto crescente",
        4 => "Lua cheia",
        5 | 7 => "Lua minguante",
        _ => "Quarto minguante",
    }
}
/// Days until it is full.
pub fn to_full(phase: f32) -> i64 {
    ((0.5 - phase).rem_euclid(1.0) * 29.53).round() as i64 % 30
}

/// Sunrise and sunset in minutes since midnight there. `None` where it stays up or down all day. `ahead`: seconds before UTC.
pub fn sun(lat: f64, lon: f64, day: Date, ahead: i64) -> Option<(i64, i64)> {
    let n = (day.days() - Date::new(day.y, 1, 1).days()) as f64;
    let g = std::f64::consts::TAU / 365.0 * n;
    // Minutes the sun is ahead of the clock, and how far north it stands.
    let eq = 229.18 * (0.000_075 + 0.001_868 * g.cos() - 0.032_077 * g.sin() - 0.014_615 * (2.0 * g).cos() - 0.040_849 * (2.0 * g).sin());
    let dec = 0.006_918 - 0.399_912 * g.cos() + 0.070_257 * g.sin() - 0.006_758 * (2.0 * g).cos() + 0.000_907 * (2.0 * g).sin() - 0.002_697 * (3.0 * g).cos() + 0.001_48 * (3.0 * g).sin();
    let lat = lat.to_radians();
    let h = (90.833f64.to_radians().cos() / (lat.cos() * dec.cos()) - lat.tan() * dec.tan()).clamp(-2.0, 2.0);
    if h.abs() > 1.0 {
        return None;
    }
    let half = h.acos().to_degrees() * 4.0;
    let noon = 720.0 - 4.0 * lon - eq + ahead as f64 / 60.0;
    Some(((noon - half).round() as i64, (noon + half).round() as i64))
}

/// "08:00-18:00", "8h às 18h", "7:30 17:30" as minutes. The end may be after midnight.
pub fn hours(s: &str) -> Option<(i64, i64)> {
    let s = s.to_lowercase().replace('h', ":").replace("às", " ").replace("as", " ");
    let one = |w: &str| {
        let (h, m) = w.split_once(':').unwrap_or((w, "0"));
        let (h, m) = (h.trim().parse::<i64>().ok()?, if m.trim().is_empty() { 0 } else { m.trim().parse::<i64>().ok()? });
        ((0..=24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
    };
    let v: Vec<i64> = s.split(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | 'a')).filter(|w| !w.is_empty()).map(one).collect::<Option<_>>()?;
    let [a, b] = v[..] else { return None };
    let b = if b <= a { b + 1440 } else { b };
    (b - a <= 1440 && b > a).then_some((a, b))
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shift {
    /// Minutes until it begins.
    Before(i64),
    /// Minutes left, and how much is over.
    Now(i64, f32),
    Over,
}
pub fn shift((a, b): (i64, i64), now: i64) -> Shift {
    let m = if b > 1440 && now < b - 1440 { now + 1440 } else { now };
    if m < a {
        Shift::Before(a - m)
    } else if m < b {
        Shift::Now(b - m, (m - a) as f32 / (b - a) as f32)
    } else {
        Shift::Over
    }
}
/// "3h 05", "45 min".
pub fn long(m: i64) -> String {
    if m < 60 { format!("{m} min") } else { format!("{}h {:02}", m / 60, m % 60) }
}
/// "R$ 12.450"
pub fn money(n: i64) -> String {
    let (s, mut out) = (n.abs().to_string(), String::new());
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("{}R$ {out}", if n < 0 { "-" } else { "" })
}
/// "5,43", and without cents where they would say nothing.
pub fn price(v: f64) -> String {
    if v >= 1000.0 { money(v.round() as i64).trim_start_matches("R$ ").to_string() } else { format!("{v:.2}").replace('.', ",") }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    pub code: String,
    pub value: f64,
    /// Against the day before, in per cent.
    pub change: f64,
}
/// What people may ask for, and what they call it.
const MONEY: [(&str, &str, &[&str]); 9] = [
    ("USD", "Dólar", &["dolar", "usd"]),
    ("EUR", "Euro", &["euro", "eur"]),
    ("GBP", "Libra", &["libra", "gbp"]),
    ("BTC", "Bitcoin", &["bitcoin", "btc"]),
    ("ETH", "Ethereum", &["ethereum", "eth"]),
    ("ARS", "Peso argentino", &["peso", "peso argentino", "ars"]),
    ("CNY", "Yuan", &["yuan", "cny"]),
    ("JPY", "Iene", &["iene", "jpy"]),
    ("CAD", "Dólar canadense", &["dolar canadense", "cad"]),
];
pub fn currencies(s: &str) -> Vec<&'static str> {
    let mut v: Vec<&str> = vec![];
    let known = |w: &str| MONEY.iter().any(|m| m.2.contains(&plain(w.trim()).as_str()));
    let words = s.split([',', ';', '\n']).flat_map(|p| if known(p) { vec![p.trim()] } else { p.split_whitespace().collect() });
    for w in words.map(plain) {
        if let Some(c) = MONEY.iter().find(|m| m.2.contains(&w.as_str())).filter(|m| !v.contains(&m.0)) {
            v.push(c.0);
        }
    }
    v.truncate(4);
    v
}
pub fn currency(code: &str) -> &'static str {
    MONEY.iter().find(|m| m.0 == code).map_or("", |m| m.1)
}
/// Where the prices come from: AwesomeAPI, without a key.
pub fn quotes_url(codes: &[&str]) -> String {
    let v: Vec<String> = codes.iter().map(|c| format!("{c}-BRL")).collect();
    format!("https://economia.awesomeapi.com.br/json/last/{}", v.join(","))
}
pub fn quotes(json: &str) -> Vec<Quote> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let n = |x: &serde_json::Value| x.as_f64().or_else(|| x.as_str()?.trim().parse().ok());
    v.as_object().into_iter().flatten().filter_map(|(_, q)| Some(Quote { code: q["code"].as_str()?.to_string(), value: n(&q["bid"]).filter(|v| *v > 0.0)?, change: n(&q["pctChange"]).unwrap_or(0.0) })).collect()
}

/// A number from 1 to `most` that nobody can foresee, the same for the same seed.
pub fn roll(seed: i64, most: i64) -> i64 {
    let mut x = (seed as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) % most.max(1) as u64) as i64 + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    fn there(city: &str, y: i32, m: u8, d: u8, minutes: i64) -> i64 {
        let utc = Date::new(y, m, d).at(minutes);
        cities(city)[0].ahead(utc) / 60
    }
    #[test]
    fn clocks_change_where_they_do() {
        assert_eq!(there("nova york", 2026, 12, 29, 0), -300);
        assert_eq!(there("Nova York", 2026, 7, 1, 0), -240);
        // 8 March 2026, 7:00 UTC, and 1 November 2026, 6:00 UTC.
        assert_eq!((there("miami", 2026, 3, 8, 419), there("miami", 2026, 3, 8, 420)), (-300, -240));
        assert_eq!((there("miami", 2026, 11, 1, 359), there("miami", 2026, 11, 1, 360)), (-240, -300));
        // 29 March and 25 October 2026, 1:00 UTC.
        assert_eq!((there("lisboa", 2026, 3, 29, 59), there("lisboa", 2026, 3, 29, 60)), (0, 60));
        assert_eq!((there("paris", 2026, 10, 25, 59), there("paris", 2026, 10, 25, 60)), (120, 60));
        assert_eq!((there("sydney", 2026, 1, 10, 0), there("sydney", 2026, 6, 10, 0)), (660, 600));
        assert_eq!((there("tóquio", 2026, 6, 1, 0), there("são paulo", 2026, 1, 1, 0)), (540, -180));
    }
    #[test]
    fn cities_as_people_write_them() {
        let n = |s: &str| cities(s).iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(n("Nova York, toquio; LISBOA, xyz, , ab"), ["Nova York", "Tóquio", "Lisboa"]);
        assert_eq!(n("paris,paris,paris,paris,paris,paris").len(), 5);
        assert!(n("").is_empty());
    }
    #[test]
    fn the_moon_is_where_it_was() {
        // Full on 3 January 2026, 10:03 UTC; new on 18 January 2026, 19:52 UTC.
        assert!((moon(Date::new(2026, 1, 3).at(603)) - 0.5).abs() < 0.025);
        let new = moon(Date::new(2026, 1, 18).at(1192));
        assert!(new < 0.025 || new > 0.975);
        assert!(lit(0.5) > 0.999 && lit(0.0) < 0.001 && (lit(0.25) - 0.5).abs() < 0.001);
        assert_eq!((moon_name(0.99), moon_name(0.5), moon_name(0.25), moon_name(0.75)), ("Lua nova", "Lua cheia", "Quarto crescente", "Quarto minguante"));
        assert_eq!((to_full(0.5), to_full(0.0)), (0, 15));
    }
    #[test]
    fn the_sun_rises_when_it_does() {
        // São Paulo, 21 December 2026: about 5:17 and 18:52. London, 21 June: about 4:43 and 21:21.
        let (a, b) = sun(-23.55, -46.63, Date::new(2026, 12, 21), -10800).unwrap();
        assert!((a - 317).abs() < 5 && (b - 1132).abs() < 5, "{a} {b}");
        let (a, b) = sun(51.5, -0.12, Date::new(2026, 6, 21), 3600).unwrap();
        assert!((a - 283).abs() < 5 && (b - 1281).abs() < 5, "{a} {b}");
        assert_eq!(sun(78.0, 15.0, Date::new(2026, 6, 21), 7200), None);
    }
    #[test]
    fn working_hours() {
        assert_eq!(hours("08:00-18:00"), Some((480, 1080)));
        assert_eq!(hours("8h às 17h30"), Some((480, 1050)));
        assert_eq!(hours("22:00 - 6:00"), Some((1320, 1800)));
        assert!(hours("").is_none() && hours("8").is_none() && hours("25:00-26:00").is_none() && hours("oi-tudo").is_none());
        assert_eq!(shift((480, 1080), 470), Shift::Before(10));
        assert_eq!(shift((480, 1080), 780), Shift::Now(300, 0.5));
        assert_eq!(shift((480, 1080), 1080), Shift::Over);
        assert_eq!(shift((1320, 1800), 60), Shift::Now(300, 0.375));
        assert_eq!((long(45), long(185)), ("45 min".into(), "3h 05".into()));
    }
    #[test]
    fn money_as_it_is_written_here() {
        assert_eq!((money(1234567), money(50), money(-1200)), ("R$ 1.234.567".into(), "R$ 50".into(), "-R$ 1.200".into()));
        assert_eq!((price(5.4279), price(512345.6)), ("5,43".into(), "512.346".into()));
        assert_eq!(currencies("dólar, Euro usd xyz btc"), ["USD", "EUR", "BTC"]);
        assert_eq!(currencies("Dólar canadense, peso argentino"), ["CAD", "ARS"]);
        let j = r#"{"USDBRL":{"code":"USD","codein":"BRL","bid":"5.2279","pctChange":"-2.52"},"EURBRL":{"code":"EUR","bid":5.8,"pctChange":0.5},"X":{"code":"X"}}"#;
        let v = quotes(j);
        assert_eq!(v.len(), 2);
        assert!(v.contains(&Quote { code: "USD".into(), value: 5.2279, change: -2.52 }) && quotes("<html>").is_empty());
    }
    #[test]
    fn a_roll_is_fair() {
        let mut n = [0; 6];
        (0..6000).for_each(|s| n[roll(s, 6) as usize - 1] += 1);
        assert!(n.iter().all(|c| (850..1150).contains(c)), "{n:?}");
        assert_eq!(roll(5, 0), 1);
    }
}
