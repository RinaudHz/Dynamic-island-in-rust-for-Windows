use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSnapshot {
    pub has_data: bool,
    pub temperature_text: String,
    pub city: String,
    pub condition_glyph: String,
    pub accent_hex: String,
}

fn map_wmo(code: i64, is_day: bool) -> (&'static str, &'static str) {
    match code {
        0 => {
            if is_day {
                ("☀", "#FDE047")
            } else {
                ("🌙", "#C4B5FD")
            }
        }
        1 | 2 => {
            if is_day {
                ("⛅", "#FDE047")
            } else {
                ("☁", "#BAE6FD")
            }
        }
        3 => ("☁", "#CBD5E1"),
        45 | 48 => ("🌫", "#CBD5E1"),
        51 | 53 | 55 | 56 | 57 => ("🌦", "#7DD3FC"),
        61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => ("🌧", "#38BDF8"),
        71 | 73 | 75 | 77 | 85 | 86 => ("❄", "#E0F2FE"),
        95 | 96 | 99 => ("⛈", "#C084FC"),
        _ => ("☀", "#FDE047"),
    }
}

pub fn fetch_local_weather() -> Option<WeatherSnapshot> {
    let (lat, lon, city) = resolve_location()?;
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,is_day&timezone=auto"
    );

    let resp = ureq::get(&url)
        .set("User-Agent", "DynamicIsland-Rust/1.0")
        .timeout(std::time::Duration::from_secs(8))
        .call()
        .ok()?;
    let val: serde_json::Value = resp.into_json().ok()?;
    let cur = val.get("current")?;
    let temp = cur.get("temperature_2m")?.as_f64()?.round() as i64;
    let code = cur.get("weather_code").and_then(|v| v.as_i64()).unwrap_or(0);
    let is_day = cur.get("is_day").and_then(|v| v.as_i64()).unwrap_or(1) == 1;
    let (glyph, hex) = map_wmo(code, is_day);

    Some(WeatherSnapshot {
        has_data: true,
        temperature_text: format!("{temp}°"),
        city,
        condition_glyph: glyph.to_string(),
        accent_hex: hex.to_string(),
    })
}

fn resolve_location() -> Option<(f64, f64, String)> {
    if let Ok(resp) = ureq::get("https://ipwho.is/")
        .set("User-Agent", "DynamicIsland-Rust/1.0")
        .timeout(std::time::Duration::from_secs(6))
        .call()
    {
        if let Ok(v) = resp.into_json::<serde_json::Value>() {
            if let (Some(lat), Some(lon)) = (
                v.get("latitude").and_then(|x| x.as_f64()),
                v.get("longitude").and_then(|x| x.as_f64()),
            ) {
                let city = v
                    .get("city")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                return Some((lat, lon, city));
            }
        }
    }

    if let Ok(resp) = ureq::get("http://ip-api.com/json/?fields=status,city,lat,lon")
        .set("User-Agent", "DynamicIsland-Rust/1.0")
        .timeout(std::time::Duration::from_secs(6))
        .call()
    {
        if let Ok(v) = resp.into_json::<serde_json::Value>() {
            if let (Some(lat), Some(lon)) = (
                v.get("lat").and_then(|x| x.as_f64()),
                v.get("lon").and_then(|x| x.as_f64()),
            ) {
                let city = v
                    .get("city")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                return Some((lat, lon, city));
            }
        }
    }

    None
}
