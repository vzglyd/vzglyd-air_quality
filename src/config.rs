use once_cell::sync::Lazy;
use serde::Deserialize;
use std::sync::Mutex;

pub const DEFAULT_LOCATION: &str = "Kyneton, VIC";
pub const DEFAULT_LATITUDE: f32 = -37.2452;
pub const DEFAULT_LONGITUDE: f32 = 144.4614;
pub const DEFAULT_TIMEZONE: &str = "Australia/Melbourne";
const QUERY_CURRENT_FIELDS: &str = "european_aqi,pm10,pm2_5,grass_pollen";

#[derive(Clone, Debug, PartialEq)]
pub struct AirQualityConfig {
    pub location: String,
    pub latitude: f32,
    pub longitude: f32,
    pub timezone: String,
}

impl Default for AirQualityConfig {
    fn default() -> Self {
        Self {
            location: DEFAULT_LOCATION.to_string(),
            latitude: DEFAULT_LATITUDE,
            longitude: DEFAULT_LONGITUDE,
            timezone: DEFAULT_TIMEZONE.to_string(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct AirQualityParams {
    location: Option<String>,
    latitude: Option<f32>,
    longitude: Option<f32>,
    timezone: Option<String>,
}

static CONFIG: Lazy<Mutex<AirQualityConfig>> =
    Lazy::new(|| Mutex::new(AirQualityConfig::default()));

pub fn current_config() -> AirQualityConfig {
    CONFIG.lock().unwrap().clone()
}

pub fn apply_params_json(bytes: &[u8]) -> Result<(), String> {
    let params = if bytes.is_empty() {
        AirQualityParams::default()
    } else {
        serde_json::from_slice::<AirQualityParams>(bytes)
            .map_err(|error| format!("invalid air-quality params JSON: {error}"))?
    };

    let mut config = CONFIG.lock().unwrap();

    if let Some(location) = params.location {
        config.location = normalize_non_empty_text(location, "location")?;
    }
    if let Some(latitude) = params.latitude {
        config.latitude = validate_latitude(latitude)?;
    }
    if let Some(longitude) = params.longitude {
        config.longitude = validate_longitude(longitude)?;
    }
    if let Some(timezone) = params.timezone {
        config.timezone = normalize_non_empty_text(timezone, "timezone")?;
    }

    Ok(())
}

pub fn build_request_path() -> String {
    let config = current_config();
    format!(
        "/v1/air-quality?latitude={latitude}&longitude={longitude}&current={current}&timezone={timezone}",
        latitude = format_coordinate(config.latitude),
        longitude = format_coordinate(config.longitude),
        current = QUERY_CURRENT_FIELDS,
        timezone = percent_encode_query_value(&config.timezone),
    )
}

fn normalize_non_empty_text(value: String, label: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("{label} must not be blank"));
    }
    Ok(trimmed.to_string())
}

fn validate_latitude(value: f32) -> Result<f32, String> {
    if !value.is_finite() {
        return Err("latitude must be a finite number".to_string());
    }
    if !(-90.0..=90.0).contains(&value) {
        return Err("latitude must be between -90 and 90".to_string());
    }
    Ok(value)
}

fn validate_longitude(value: f32) -> Result<f32, String> {
    if !value.is_finite() {
        return Err("longitude must be a finite number".to_string());
    }
    if !(-180.0..=180.0).contains(&value) {
        return Err("longitude must be between -180 and 180".to_string());
    }
    Ok(value)
}

fn format_coordinate(value: f32) -> String {
    let formatted = format!("{value:.4}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn percent_encode_query_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(hex_digit(byte >> 4));
            encoded.push(hex_digit(byte & 0x0F));
        }
    }
    encoded
}

fn hex_digit(value: u8) -> char {
    match value {
        0..=9 => char::from(b'0' + value),
        _ => char::from(b'A' + (value - 10)),
    }
}

#[cfg(test)]
pub fn reset_for_tests() {
    *CONFIG.lock().unwrap() = AirQualityConfig::default();
}
