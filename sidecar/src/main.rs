use std::cell::RefCell;

#[cfg(target_arch = "wasm32")]
use air_quality_slide::build_request_path;
#[cfg(target_arch = "wasm32")]
use vzglyd_sidecar::{
    Error, https_get_text, info_log, poll_loop, trace_scope, trace_scope_with_attrs,
};

const MIN_FETCH_INTERVAL_SECS: u64 = 15 * 60;

thread_local! {
    static AIR_QUALITY_STATE: RefCell<AirQualityState> = RefCell::new(AirQualityState::new());
}

#[derive(Default)]
struct AirQualityState {
    last_attempt_secs: Option<u64>,
    cached_payload: Option<Vec<u8>>,
}

impl AirQualityState {
    const fn new() -> Self {
        Self {
            last_attempt_secs: None,
            cached_payload: None,
        }
    }

    fn cached_payload_if_fresh(&self, now_secs: u64) -> Option<Vec<u8>> {
        let last_attempt_secs = self.last_attempt_secs?;
        if now_secs.saturating_sub(last_attempt_secs) < MIN_FETCH_INTERVAL_SECS {
            return self.cached_payload.clone();
        }
        None
    }

    fn note_attempt(&mut self, now_secs: u64) {
        self.last_attempt_secs = Some(now_secs);
    }

    #[cfg(target_arch = "wasm32")]
    fn cached_payload(&self) -> Option<Vec<u8>> {
        self.cached_payload.clone()
    }

    fn store_payload(&mut self, payload: Vec<u8>) {
        self.cached_payload = Some(payload);
    }
}

#[cfg(target_arch = "wasm32")]
fn fetch() -> Result<Vec<u8>, Error> {
    let mut trace = trace_scope("air_quality_fetch");
    let now_secs = now_unix_secs();

    if let Some(payload) =
        AIR_QUALITY_STATE.with(|state| state.borrow().cached_payload_if_fresh(now_secs))
    {
        trace.set_status("cache_hit");
        trace.add_attr("bytes", payload.len().to_string());
        return Ok(payload);
    }

    AIR_QUALITY_STATE.with(|state| state.borrow_mut().note_attempt(now_secs));
    info_log("fetching live air-quality payload");

    match fetch_live_payload(now_secs) {
        Ok(payload) => {
            AIR_QUALITY_STATE.with(|state| state.borrow_mut().store_payload(payload.clone()));
            trace.set_status("fresh");
            trace.add_attr("bytes", payload.len().to_string());
            Ok(payload)
        }
        Err(error) => {
            if let Some(payload) = AIR_QUALITY_STATE.with(|state| state.borrow().cached_payload()) {
                info_log("live air-quality fetch failed; serving cached payload");
                trace.set_status("cached_fallback");
                trace.add_attr("error", error.to_string());
                trace.add_attr("bytes", payload.len().to_string());
                return Ok(payload);
            }
            trace.set_status("error");
            trace.add_attr("error", error.to_string());
            Err(error)
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn fetch_live_payload(now_secs: u64) -> Result<Vec<u8>, Error> {
    let request_path = build_request_path();
    let mut trace =
        trace_scope_with_attrs("air_quality_fetch_live", &[("path", request_path.as_str())]);
    let body = {
        let _request_trace = trace_scope("https_get_text");
        https_get_text("air-quality-api.open-meteo.com", &request_path)?
    };
    trace.add_attr("response_bytes", body.len().to_string());
    let payload = {
        let _parse_trace = trace_scope("parse_response");
        air_quality_slide::parse_response(&body, now_secs).map_err(Error::Io)?
    };
    let bytes = {
        let _encode_trace = trace_scope("payload_encode");
        serde_json::to_vec(&payload).map_err(|error| Error::Io(error.to_string()))?
    };
    trace.set_status("ok");
    trace.add_attr("payload_bytes", bytes.len().to_string());
    Ok(bytes)
}

#[cfg(target_arch = "wasm32")]
fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn sidecar_main() {
    poll_loop((MIN_FETCH_INTERVAL_SECS as u32).max(1), fetch);
}

#[cfg(target_arch = "wasm32")]
vzglyd_sidecar::export_traced_main!("air_quality_sidecar", sidecar_main);

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    println!("air-quality-sidecar is intended for wasm32-wasip1");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_cached_payload_inside_five_minute_window() {
        let mut state = AirQualityState::new();
        state.note_attempt(100);
        state.store_payload(b"cached".to_vec());

        assert_eq!(state.cached_payload_if_fresh(399), Some(b"cached".to_vec()));
    }

    #[test]
    fn invalidates_cached_payload_after_five_minutes() {
        let mut state = AirQualityState::new();
        state.note_attempt(100);
        state.store_payload(b"cached".to_vec());

        assert_eq!(
            state.cached_payload_if_fresh(100 + MIN_FETCH_INTERVAL_SECS - 1),
            Some(b"cached".to_vec())
        );
        assert_eq!(
            state.cached_payload_if_fresh(100 + MIN_FETCH_INTERVAL_SECS),
            None
        );
    }

    #[test]
    fn missing_cached_payload_never_short_circuits_fetch() {
        let mut state = AirQualityState::new();
        state.note_attempt(100);

        assert_eq!(state.cached_payload_if_fresh(101), None);
    }

    #[test]
    fn future_clock_skew_keeps_cache_valid() {
        let mut state = AirQualityState::new();
        state.note_attempt(100);
        state.store_payload(b"cached".to_vec());

        assert_eq!(state.cached_payload_if_fresh(50), Some(b"cached".to_vec()));
    }
}
