use std::sync::Arc;

use futures::AsyncReadExt as _;
use gpui::http_client::{AsyncBody, HttpClient};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct City {
    pub name: &'static str,
    pub latitude: f64,
    pub longitude: f64,
}

pub const CITIES: [City; 4] = [
    City {
        name: "London",
        latitude: 51.5074,
        longitude: -0.1278,
    },
    City {
        name: "New York",
        latitude: 40.7128,
        longitude: -74.0060,
    },
    City {
        name: "Tokyo",
        latitude: 35.6762,
        longitude: 139.6503,
    },
    City {
        name: "Berlin",
        latitude: 52.5200,
        longitude: 13.4050,
    },
];

#[derive(Clone, Debug)]
pub struct CurrentWeather {
    pub city: &'static str,
    pub temperature_c: f64,
    pub humidity_pct: u32,
    pub wind_kmh: f64,
    pub condition: &'static str,
    pub observed_at: String,
}

#[derive(Deserialize)]
struct OpenMeteoResponse {
    current: OpenMeteoCurrent,
}

#[derive(Deserialize)]
struct OpenMeteoCurrent {
    time: String,
    temperature_2m: f64,
    relative_humidity_2m: u32,
    wind_speed_10m: f64,
    weather_code: u8,
}

pub struct WeatherClient {
    http: Arc<dyn HttpClient>,
}

impl WeatherClient {
    pub fn new(http: Arc<dyn HttpClient>) -> Self {
        Self { http }
    }

    pub async fn fetch_current(&self, city: City) -> Result<CurrentWeather, String> {
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,relative_humidity_2m,wind_speed_10m,weather_code&timezone=auto",
            city.latitude, city.longitude
        );

        let mut response = self
            .http
            .get(&url, AsyncBody::empty(), true)
            .await
            .map_err(|err| format!("Request failed: {err}"))?;

        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status().as_u16()));
        }

        let mut body = Vec::new();
        response
            .body_mut()
            .read_to_end(&mut body)
            .await
            .map_err(|err| format!("Failed to read response: {err}"))?;

        let parsed: OpenMeteoResponse =
            serde_json::from_slice(&body).map_err(|err| format!("Invalid JSON: {err}"))?;

        let observed_at = parsed
            .current
            .time
            .split('T')
            .nth(1)
            .unwrap_or(&parsed.current.time)
            .to_string();

        Ok(CurrentWeather {
            city: city.name,
            temperature_c: parsed.current.temperature_2m,
            humidity_pct: parsed.current.relative_humidity_2m,
            wind_kmh: parsed.current.wind_speed_10m,
            condition: describe_weather_code(parsed.current.weather_code),
            observed_at,
        })
    }
}

fn describe_weather_code(code: u8) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 | 77 => "Snow",
        80..=82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Unknown",
    }
}
