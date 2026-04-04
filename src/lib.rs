mod channel_runtime;
mod config;
mod date_utils;
mod text_slide;

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use text_slide::{Palette, TextAlign, TextBlock, Vertex};
#[cfg(target_arch = "wasm32")]
use vzglyd_slide::params_buf;
#[cfg(any(target_arch = "wasm32", test))]
use vzglyd_slide::trace_scope;
#[cfg(target_arch = "wasm32")]
use vzglyd_slide::trace_scope_with_attrs;
use vzglyd_slide::{RuntimeOverlay, SlideSpec};

pub use config::{apply_params_json, build_request_path};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AirQualityPayload {
    pub location: String,
    pub grass_pollen: String,
    pub pollen_level: String,
    pub pollen_color: String,
    pub aqi: String,
    pub aqi_level: String,
    pub aqi_color: String,
    pub pm25: String,
    pub pm10: String,
    pub updated: String,
}

#[derive(Deserialize)]
struct ApiResponse {
    current: Option<CurrentConditions>,
}

#[derive(Deserialize)]
struct CurrentConditions {
    grass_pollen: Option<f32>,
    european_aqi: Option<f32>,
    #[serde(rename = "pm2_5")]
    pm25: Option<f32>,
    pm10: Option<f32>,
    time: Option<String>,
}

static SPEC_BYTES: Lazy<Vec<u8>> =
    Lazy::new(|| text_slide::serialize_spec(&air_quality_slide_spec()));

#[cfg(target_arch = "wasm32")]
params_buf!(512);

pub fn parse_response(body: &str, now_secs: u64) -> Result<AirQualityPayload, String> {
    let parsed: ApiResponse =
        serde_json::from_str(body).map_err(|error| format!("invalid air-quality JSON: {error}"))?;
    let current = parsed.current.unwrap_or(CurrentConditions {
        grass_pollen: None,
        european_aqi: None,
        pm25: None,
        pm10: None,
        time: None,
    });
    let (pollen_level, pollen_color) = classify_pollen(current.grass_pollen);
    let (aqi_level, aqi_color) = classify_aqi(current.european_aqi);
    let configured = config::current_config();

    Ok(AirQualityPayload {
        location: configured.location,
        grass_pollen: format_measurement(current.grass_pollen, "grains/m3"),
        pollen_level: pollen_level.to_string(),
        pollen_color: pollen_color.to_string(),
        aqi: current
            .european_aqi
            .map(|value| value.round() as i32)
            .unwrap_or(0)
            .to_string(),
        aqi_level: aqi_level.to_string(),
        aqi_color: aqi_color.to_string(),
        pm25: format_measurement(current.pm25, "ug/m3"),
        pm10: format_measurement(current.pm10, "ug/m3"),
        updated: format_updated_label(current.time.as_deref(), now_secs),
    })
}

pub fn air_quality_slide_spec() -> SlideSpec<Vertex> {
    text_slide::default_panel_spec("air_quality_scene", build_overlay(None), palette())
}

pub fn serialized_spec() -> &'static [u8] {
    &SPEC_BYTES
}

#[cfg(any(target_arch = "wasm32", test))]
fn serialize_runtime_overlay(payload: Option<&AirQualityPayload>) -> Vec<u8> {
    text_slide::serialize_overlay(&build_overlay(payload))
}

#[cfg(any(target_arch = "wasm32", test))]
fn apply_payload_update(
    current: &mut Option<AirQualityPayload>,
    overlay_bytes: &mut Vec<u8>,
    payload: AirQualityPayload,
) -> bool {
    let mut trace = trace_scope("apply_payload_update");
    if current.as_ref() == Some(&payload) {
        trace.set_status("unchanged");
        return false;
    }

    *current = Some(payload);
    {
        let _serialize_trace = trace_scope("overlay_serialize");
        *overlay_bytes = serialize_runtime_overlay(current.as_ref());
    }
    trace.set_status("updated");
    true
}

fn build_overlay(payload: Option<&AirQualityPayload>) -> RuntimeOverlay<Vertex> {
    if let Some(payload) = payload {
        let aqi_line = format!("{} ({})", payload.aqi_level, payload.aqi);
        let particulate_line = format!("PM2.5 {}   PM10 {}", payload.pm25, payload.pm10);
        let updated_line = format!("Updated {}", payload.updated);
        let mut blocks = vec![TextBlock {
            text: "AIR & POLLEN",
            x: 160.0,
            y: 26.0,
            scale: 1.10,
            color: [0.86, 1.0, 0.84, 1.0],
            align: TextAlign::Center,
            wrap_cols: None,
        }];
        blocks.push(TextBlock {
            text: &payload.location,
            x: 160.0,
            y: 46.0,
            scale: 0.85,
            color: [0.72, 0.82, 0.92, 1.0],
            align: TextAlign::Center,
            wrap_cols: None,
        });
        blocks.push(TextBlock {
            text: "Grass pollen",
            x: 42.0,
            y: 74.0,
            scale: 0.82,
            color: [0.68, 0.76, 0.84, 1.0],
            align: TextAlign::Left,
            wrap_cols: None,
        });
        blocks.push(TextBlock {
            text: &payload.pollen_level,
            x: 42.0,
            y: 90.0,
            scale: 1.40,
            color: level_color(&payload.pollen_color),
            align: TextAlign::Left,
            wrap_cols: None,
        });
        blocks.push(TextBlock {
            text: &payload.grass_pollen,
            x: 42.0,
            y: 112.0,
            scale: 0.82,
            color: [0.88, 0.92, 0.98, 1.0],
            align: TextAlign::Left,
            wrap_cols: None,
        });
        blocks.push(TextBlock {
            text: "Air quality",
            x: 42.0,
            y: 136.0,
            scale: 0.82,
            color: [0.68, 0.76, 0.84, 1.0],
            align: TextAlign::Left,
            wrap_cols: None,
        });
        blocks.push(TextBlock {
            text: &aqi_line,
            x: 42.0,
            y: 152.0,
            scale: 1.05,
            color: level_color(&payload.aqi_color),
            align: TextAlign::Left,
            wrap_cols: None,
        });
        blocks.push(TextBlock {
            text: &particulate_line,
            x: 42.0,
            y: 176.0,
            scale: 0.76,
            color: [0.88, 0.92, 0.98, 1.0],
            align: TextAlign::Left,
            wrap_cols: Some(30),
        });
        blocks.push(TextBlock {
            text: &updated_line,
            x: 160.0,
            y: 196.0,
            scale: 0.80,
            color: [0.68, 0.76, 0.84, 1.0],
            align: TextAlign::Center,
            wrap_cols: None,
        });
        return text_slide::compose_overlay(&blocks);
    }

    text_slide::compose_overlay(&[
        TextBlock {
            text: "AIR & POLLEN",
            x: 160.0,
            y: 26.0,
            scale: 1.10,
            color: [0.86, 1.0, 0.84, 1.0],
            align: TextAlign::Center,
            wrap_cols: None,
        },
        TextBlock {
            text: "Loading air-quality readings...",
            x: 160.0,
            y: 110.0,
            scale: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
            align: TextAlign::Center,
            wrap_cols: Some(24),
        },
    ])
}

fn palette() -> Palette {
    Palette {
        background: [0.03, 0.08, 0.08, 1.0],
        panel: [0.08, 0.14, 0.14, 0.96],
        accent: [0.26, 0.76, 0.52, 0.96],
        accent_soft: [0.10, 0.28, 0.18, 0.96],
    }
}

fn classify_pollen(value: Option<f32>) -> (&'static str, &'static str) {
    match value {
        None => ("Unknown", "dark_gray"),
        Some(v) if v < 1.0 => ("None", "green"),
        Some(v) if v < 5.0 => ("Low", "green"),
        Some(v) if v < 20.0 => ("Moderate", "yellow"),
        Some(v) if v < 50.0 => ("High", "orange"),
        Some(_) => ("Very High", "red"),
    }
}

fn classify_aqi(value: Option<f32>) -> (&'static str, &'static str) {
    match value {
        None => ("Unknown", "dark_gray"),
        Some(v) if v <= 20.0 => ("Good", "green"),
        Some(v) if v <= 40.0 => ("Fair", "yellow"),
        Some(v) if v <= 60.0 => ("Moderate", "orange"),
        Some(v) if v <= 80.0 => ("Poor", "red"),
        Some(v) if v <= 100.0 => ("Very Poor", "red"),
        Some(_) => ("Hazardous", "red"),
    }
}

fn format_measurement(value: Option<f32>, unit: &str) -> String {
    format!("{:.1} {}", value.unwrap_or(0.0), unit)
}

fn format_updated_label(api_time: Option<&str>, now_secs: u64) -> String {
    api_time
        .and_then(extract_hhmm_from_iso)
        .unwrap_or_else(|| date_utils::utc_hhmm_from_unix(now_secs))
}

fn extract_hhmm_from_iso(value: &str) -> Option<String> {
    let hhmm = value.get(11..16)?;
    let bytes = hhmm.as_bytes();
    if bytes.len() != 5
        || !bytes[0].is_ascii_digit()
        || !bytes[1].is_ascii_digit()
        || bytes[2] != b':'
        || !bytes[3].is_ascii_digit()
        || !bytes[4].is_ascii_digit()
    {
        return None;
    }
    Some(hhmm.to_string())
}

fn level_color(name: &str) -> [f32; 4] {
    match name {
        "green" => [0.54, 0.90, 0.56, 1.0],
        "yellow" => [0.98, 0.92, 0.54, 1.0],
        "orange" => [1.0, 0.74, 0.44, 1.0],
        "red" => [1.0, 0.58, 0.52, 1.0],
        _ => [0.76, 0.80, 0.88, 1.0],
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn vzglyd_spec_ptr() -> *const u8 {
    SPEC_BYTES.as_ptr()
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn vzglyd_spec_len() -> u32 {
    SPEC_BYTES.len() as u32
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn vzglyd_abi_version() -> u32 {
    vzglyd_slide::ABI_VERSION
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn vzglyd_configure(len: i32) -> i32 {
    let len = len.max(0) as usize;
    let len_str = len.to_string();
    let mut trace = trace_scope_with_attrs("vzglyd_configure", &[("bytes", len_str.as_str())]);
    let bytes = unsafe { &VZGLYD_PARAMS_BUF[..len] };
    match apply_params_json(bytes) {
        Ok(()) => {
            trace.set_status("ok");
            0
        }
        Err(error) => {
            eprintln!("air_quality_slide configure failed: {error}");
            trace.set_status("error");
            trace.add_attr("error", error.clone());
            -1
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn vzglyd_init() -> i32 {
    let mut trace = trace_scope("vzglyd_init");
    runtime_state::state().refresh();
    trace.set_status("ok");
    0
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn vzglyd_update(dt: f32) -> i32 {
    let dt_ms = format!("{:.3}", dt * 1000.0);
    let mut trace = trace_scope_with_attrs("vzglyd_update", &[("dt_ms", dt_ms.as_str())]);
    let mut state = runtime_state::state();
    let mut trace_status = "idle";
    let payload = {
        let mut poll_trace = trace_scope("channel_poll");
        let payload = channel_runtime::poll_json::<AirQualityPayload>(&mut state.response_buf);
        poll_trace.set_status(if payload.is_some() { "data" } else { "empty" });
        payload
    };
    if let Some(payload) = payload {
        let changed = state.apply_payload(payload);
        trace.add_attr("payload_changed", changed.to_string());
        trace_status = if changed { "changed" } else { "unchanged" };
        trace.set_status(trace_status);
        if changed {
            return 1;
        }
    }
    trace.set_status(trace_status);
    0
}

#[cfg(target_arch = "wasm32")]
mod runtime_state {
    use std::sync::{Mutex, MutexGuard, OnceLock};

    use super::{
        AirQualityPayload, apply_payload_update, channel_runtime, serialize_runtime_overlay,
        trace_scope,
    };

    pub struct RuntimeState {
        pub payload: Option<AirQualityPayload>,
        pub overlay_bytes: Vec<u8>,
        pub response_buf: Vec<u8>,
    }

    impl RuntimeState {
        fn new() -> Self {
            let mut state = Self {
                payload: None,
                overlay_bytes: Vec::new(),
                response_buf: vec![0u8; channel_runtime::CHANNEL_BUF_BYTES],
            };
            state.refresh();
            state
        }

        pub fn refresh(&mut self) {
            let _trace = trace_scope("overlay_rebuild");
            self.overlay_bytes = serialize_runtime_overlay(self.payload.as_ref());
        }

        pub fn apply_payload(&mut self, payload: AirQualityPayload) -> bool {
            apply_payload_update(&mut self.payload, &mut self.overlay_bytes, payload)
        }
    }

    static STATE: OnceLock<Mutex<RuntimeState>> = OnceLock::new();

    pub fn state() -> MutexGuard<'static, RuntimeState> {
        STATE
            .get_or_init(|| Mutex::new(RuntimeState::new()))
            .lock()
            .unwrap()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn vzglyd_overlay_ptr() -> *const u8 {
    runtime_state::state().overlay_bytes.as_ptr()
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn vzglyd_overlay_len() -> u32 {
    runtime_state::state().overlay_bytes.len() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use once_cell::sync::Lazy;
    use std::sync::Mutex;

    static TEST_MUTEX: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

    fn sample_payload(updated: &str, pollen_level: &str) -> AirQualityPayload {
        AirQualityPayload {
            location: "Kyneton, VIC".to_string(),
            grass_pollen: "12.0 grains/m3".to_string(),
            pollen_level: pollen_level.to_string(),
            pollen_color: "yellow".to_string(),
            aqi: "35".to_string(),
            aqi_level: "Fair".to_string(),
            aqi_color: "yellow".to_string(),
            pm25: "8.2 ug/m3".to_string(),
            pm10: "14.3 ug/m3".to_string(),
            updated: updated.to_string(),
        }
    }

    #[test]
    fn spec_valid() {
        air_quality_slide_spec().validate().unwrap();
    }

    #[test]
    fn pollen_levels_match_expected_buckets() {
        assert_eq!(classify_pollen(Some(0.0)).0, "None");
        assert_eq!(classify_pollen(Some(10.0)).0, "Moderate");
        assert_eq!(classify_pollen(Some(60.0)).0, "Very High");
    }

    #[test]
    fn parse_response_maps_fields() {
        let _guard = TEST_MUTEX.lock().unwrap();
        config::reset_for_tests();
        let body = r#"{"current":{"grass_pollen":12.0,"european_aqi":35,"pm2_5":8.2,"pm10":14.3}}"#;
        let payload = parse_response(body, 0).expect("parse air-quality response");
        assert_eq!(payload.location, "Kyneton, VIC");
        assert_eq!(payload.pollen_level, "Moderate");
        assert_eq!(payload.aqi_level, "Fair");
        assert_eq!(payload.pm25, "8.2 ug/m3");
        assert_eq!(payload.updated, "00:00");
    }

    #[test]
    fn build_request_path_uses_configured_values() {
        let _guard = TEST_MUTEX.lock().unwrap();
        config::reset_for_tests();
        apply_params_json(
            br#"{"location":"Castlemaine, VIC","latitude":-37.06,"longitude":144.22,"timezone":"Australia/Sydney"}"#,
        )
        .expect("configure air-quality slide");

        assert_eq!(
            build_request_path(),
            "/v1/air-quality?latitude=-37.06&longitude=144.22&current=european_aqi,pm10,pm2_5,grass_pollen&timezone=Australia%2FSydney"
        );
    }

    #[test]
    fn parse_response_prefers_api_local_time() {
        let _guard = TEST_MUTEX.lock().unwrap();
        config::reset_for_tests();
        apply_params_json(br#"{"location":"Daylesford, VIC"}"#).expect("configure location");
        let body = r#"{"current":{"time":"2026-04-03T14:20","grass_pollen":1.2,"european_aqi":18,"pm2_5":3.1,"pm10":4.4}}"#;

        let payload = parse_response(body, 0).expect("parse air-quality response");
        assert_eq!(payload.location, "Daylesford, VIC");
        assert_eq!(payload.updated, "14:20");
    }

    #[test]
    fn identical_payload_does_not_trigger_overlay_rebuild() {
        let first_payload = sample_payload("14:20", "Moderate");
        let mut payload = None;
        let mut overlay_bytes = serialize_runtime_overlay(None);

        assert!(apply_payload_update(
            &mut payload,
            &mut overlay_bytes,
            first_payload.clone()
        ));

        let initial_overlay = overlay_bytes.clone();
        assert!(!apply_payload_update(
            &mut payload,
            &mut overlay_bytes,
            first_payload
        ));
        assert_eq!(overlay_bytes, initial_overlay);
    }

    #[test]
    fn changed_payload_rebuilds_overlay() {
        let mut payload = None;
        let mut overlay_bytes = serialize_runtime_overlay(None);

        assert!(apply_payload_update(
            &mut payload,
            &mut overlay_bytes,
            sample_payload("14:20", "Moderate")
        ));

        let initial_overlay = overlay_bytes.clone();
        assert!(apply_payload_update(
            &mut payload,
            &mut overlay_bytes,
            sample_payload("14:25", "High")
        ));
        assert_ne!(overlay_bytes, initial_overlay);
    }
}
