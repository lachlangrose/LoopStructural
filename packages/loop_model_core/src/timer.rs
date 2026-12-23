//! A timer for the build times.

/// The time since the start of a solve. `Instant::now` panics on `wasm32-unknown-unknown`,
/// thus there is no clock on that target and `seconds` gives NaN.
pub(crate) struct Timer(
    #[cfg(not(all(target_family = "wasm", target_os = "unknown")))] std::time::Instant,
);

impl Timer {
    pub(crate) fn start() -> Self {
        Self(
            #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
            std::time::Instant::now(),
        )
    }

    pub(crate) fn seconds(&self) -> f64 {
        #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
        return self.0.elapsed().as_secs_f64();
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        f64::NAN
    }
}
