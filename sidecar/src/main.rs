use std::cell::RefCell;

#[cfg(target_arch = "wasm32")]
use air_quality_slide::build_request_path;
#[cfg(target_arch = "wasm32")]
use vzglyd_sidecar::{Error, https_get_text, info_log, poll_loop};

const MIN_FETCH_INTERVAL_SECS: u64 = 5 * 60;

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
    let now_secs = now_unix_secs();

    if let Some(payload) = AIR_QUALITY_STATE.with(|state| state.borrow().cached_payload_if_fresh(now_secs)) {
        return Ok(payload);
    }

    AIR_QUALITY_STATE.with(|state| state.borrow_mut().note_attempt(now_secs));
    info_log("fetching live air-quality payload");

    match fetch_live_payload(now_secs) {
        Ok(payload) => {
            AIR_QUALITY_STATE.with(|state| state.borrow_mut().store_payload(payload.clone()));
            Ok(payload)
        }
        Err(error) => {
            if let Some(payload) = AIR_QUALITY_STATE.with(|state| state.borrow().cached_payload()) {
                info_log("live air-quality fetch failed; serving cached payload");
                return Ok(payload);
            }
            Err(error)
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn fetch_live_payload(now_secs: u64) -> Result<Vec<u8>, Error> {
    let request_path = build_request_path();
    let body = https_get_text("air-quality-api.open-meteo.com", &request_path)?;
    let payload = air_quality_slide::parse_response(&body, now_secs).map_err(Error::Io)?;
    serde_json::to_vec(&payload).map_err(|error| Error::Io(error.to_string()))
}

#[cfg(target_arch = "wasm32")]
fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn main() {
    poll_loop((MIN_FETCH_INTERVAL_SECS as u32).max(1), fetch);
}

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

        assert_eq!(state.cached_payload_if_fresh(400), None);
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
