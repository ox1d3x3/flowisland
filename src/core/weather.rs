//! Weather from Open-Meteo: what to ask for, and what the answer means.
use serde::{Deserialize, Serialize};

pub const SOURCE: &str = "https://open-meteo.com/";

/// A town the user picked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sky {
    Clear,
    Fair,
    Cloud,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Storm,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hour {
    /// Seconds since 1970.
    pub time: i64,
    pub temp: f32,
    pub code: u8,
    pub day: bool,
    /// Chance of rain or snow in percent.
    pub wet: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub time: i64,
    pub code: u8,
    pub low: f32,
    pub high: f32,
}

/// Temperatures in °C and wind in km/h.
#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub place: String,
    pub temp: f32,
    pub feels: f32,
    pub humidity: u8,
    pub wind: f32,
    pub code: u8,
    pub day: bool,
    /// The place's distance from UTC in seconds.
    pub offset: i64,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
}

pub fn sky(code: u8) -> Sky {
    match code {
        0 => Sky::Clear,
        1 | 2 => Sky::Fair,
        45 | 48 => Sky::Fog,
        51..=57 => Sky::Drizzle,
        61..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95..=99 => Sky::Storm,
        _ => Sky::Cloud,
    }
}

pub fn words(code: u8) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mostly clear",
        2 => "Partly cloudy",
        3 => "Cloudy",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 | 66 | 67 => "Freezing rain",
        61 | 80 => "Light rain",
        63 | 81 => "Rain",
        65 | 82 => "Heavy rain",
        71 | 85 => "Light snow",
        73 | 77 => "Snow",
        75 | 86 => "Heavy snow",
        95..=99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

/// Rounded, without a minus in front of zero.
pub fn degrees(c: f32, fahrenheit: bool) -> String {
    let t = if fahrenheit { c * 1.8 + 32.0 } else { c };
    format!("{}°", t.round() as i32)
}

pub fn speed(kmh: f32, miles: bool) -> String {
    if miles { format!("{} mph", (kmh * 0.6214).round()) } else { format!("{} km/h", kmh.round()) }
}

/// "15:00" or "3 PM", as the user's clock has it.
pub fn hour(h: i64, twelve: bool) -> String {
    match h {
        h if !twelve => format!("{h:02}:00"),
        h => format!("{} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }),
    }
}

/// Coordinates are cut to about a kilometre: enough for the weather, too coarse for a street.
pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.2}&longitude={lon:.2}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m\
         &hourly=temperature_2m,weather_code,is_day,precipitation_probability&forecast_hours=19\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=6&timezone=auto&timeformat=unixtime"
    )
}

pub fn search_url(name: &str) -> String {
    let safe: String = name.trim().bytes().take(120).map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("https://geocoding-api.open-meteo.com/v1/search?count=1&language=en&format=json&name={safe}")
}

/// The best match for a searched town, or None if there is no such place.
pub fn found(json: &[u8]) -> Result<Option<Place>, String> {
    #[derive(Deserialize)]
    struct Hit { name: String, latitude: f64, longitude: f64 }
    #[derive(Deserialize)]
    struct Answer { #[serde(default)] results: Vec<Hit> }
    let a: Answer = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    Ok(a.results.into_iter().next().map(|h| Place { name: h.name.chars().take(60).collect(), lat: h.latitude, lon: h.longitude }))
}

pub fn read(json: &[u8], place: &str) -> Result<Weather, String> {
    #[derive(Deserialize)]
    struct Current { temperature_2m: f32, apparent_temperature: Option<f32>, relative_humidity_2m: Option<f32>, is_day: Option<u8>, weather_code: Option<u8>, wind_speed_10m: Option<f32> }
    #[derive(Deserialize)]
    struct Hourly { time: Vec<i64>, temperature_2m: Vec<Option<f32>>, weather_code: Vec<Option<u8>>, #[serde(default)] is_day: Vec<Option<u8>>, #[serde(default)] precipitation_probability: Vec<Option<f32>> }
    #[derive(Deserialize)]
    struct Daily { time: Vec<i64>, weather_code: Vec<Option<u8>>, temperature_2m_max: Vec<Option<f32>>, temperature_2m_min: Vec<Option<f32>> }
    #[derive(Deserialize)]
    struct Answer { #[serde(default)] utc_offset_seconds: i64, current: Current, hourly: Hourly, daily: Daily }
    fn at<T: Copy>(v: &[Option<T>], i: usize) -> Option<T> {
        v.get(i).copied().flatten()
    }
    let a: Answer = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let (h, d, c) = (&a.hourly, &a.daily, &a.current);
    Ok(Weather {
        place: place.into(),
        temp: c.temperature_2m,
        feels: c.apparent_temperature.unwrap_or(c.temperature_2m),
        humidity: c.relative_humidity_2m.unwrap_or(0.0).clamp(0.0, 100.0) as u8,
        wind: c.wind_speed_10m.unwrap_or(0.0),
        code: c.weather_code.unwrap_or(3),
        day: c.is_day != Some(0),
        offset: a.utc_offset_seconds.clamp(-86_400, 86_400),
        hours: h.time.iter().enumerate().filter_map(|(i, t)| {
            Some(Hour { time: *t, temp: at(&h.temperature_2m, i)?, code: at(&h.weather_code, i)?, day: at(&h.is_day, i) != Some(0), wet: at(&h.precipitation_probability, i).map(|p| p.clamp(0.0, 100.0) as u8) })
        }).collect(),
        days: d.time.iter().enumerate().filter_map(|(i, t)| {
            Some(Day { time: *t, code: at(&d.weather_code, i)?, low: at(&d.temperature_2m_min, i)?, high: at(&d.temperature_2m_max, i)? })
        }).collect(),
    })
}

/// Hour of the day at the place, 0 to 23.
pub fn hour_there(time: i64, offset: i64) -> u32 {
    ((time + offset).rem_euclid(86_400) / 3600) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = r#"{"latitude":52.52,"utc_offset_seconds":3600,"timezone":"Europe/Berlin",
        "current":{"time":1767135600,"interval":900,"temperature_2m":-0.4,"apparent_temperature":-4.1,"relative_humidity_2m":81,"is_day":0,"weather_code":71,"wind_speed_10m":14.8},
        "hourly":{"time":[1767135600,1767139200,1767142800],"temperature_2m":[-0.4,null,-1.0],"weather_code":[71,71,3],"is_day":[0,0,0],"precipitation_probability":[55,60,null]},
        "daily":{"time":[1767135600,1767222000],"weather_code":[73,0],"temperature_2m_max":[1.2,3.4],"temperature_2m_min":[-3.0,null]}}"#;

    #[test]
    fn reads_an_answer() {
        let w = read(ANSWER.as_bytes(), "Berlin").unwrap();
        assert_eq!((w.temp, w.humidity, w.day, sky(w.code), w.place.as_str()), (-0.4, 81, false, Sky::Snow, "Berlin"));
        // Hours and days with gaps are left out.
        assert_eq!((w.hours.len(), w.days.len(), w.hours[0].wet, w.hours[1].wet), (2, 1, Some(55), None));
        assert_eq!(hour_there(w.hours[0].time, w.offset), 0);
        for bad in ["", "{}", "[]", r#"{"error":true,"reason":"x"}"#] {
            assert!(read(bad.as_bytes(), "x").is_err());
        }
    }

    #[test]
    fn temperatures_and_wind() {
        assert_eq!([degrees(-0.4, false), degrees(21.5, false), degrees(-0.4, true), degrees(100.0, true)], ["0°", "22°", "31°", "212°"]);
        assert_eq!([speed(14.8, false), speed(100.0, true)], ["15 km/h", "62 mph"]);
    }

    #[test]
    fn addresses() {
        assert!(search_url(" São Paulo&x=1 ").ends_with("name=S%C3%A3o%20Paulo%26x%3D1"));
        assert!(forecast_url(52.523456, -13.41999).contains("latitude=52.52&longitude=-13.42&"));
    }

    #[test]
    fn finds_places() {
        let p = found(br#"{"results":[{"id":1,"name":"Dhaka","latitude":23.7,"longitude":90.4,"country":"Bangladesh"}]}"#).unwrap().unwrap();
        assert_eq!((p.name.as_str(), p.lat), ("Dhaka", 23.7));
        assert_eq!(found(br#"{"generationtime_ms":0.5}"#), Ok(None));
        assert!(found(b"<html>").is_err());
    }
}
