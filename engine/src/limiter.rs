use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;

/// Keep-alive floor in bytes/sec when Smart Pause is enabled (2 KB/s).
/// Prevents TCP connections from timing out while effectively halting download saturation.
pub const SMART_PAUSE_FLOOR_BPS: u64 = 2048;

/// Default maximum line bandwidth in bytes/sec (100 Mbps = 12,500,000 B/s).
pub const DEFAULT_MAX_BPS: u64 = 12_500_000;

/// Token bucket rate limiter for a single direction (download or upload).
#[derive(Debug, Clone)]
pub struct TokenBucket {
    rate_bps: u64,
    capacity: f64,
    tokens: f64,
    last_refill: Instant,
}

impl TokenBucket {
    pub fn new(rate_bps: u64, now: Instant) -> Self {
        let cap = Self::burst_capacity(rate_bps);
        Self {
            rate_bps,
            capacity: cap,
            tokens: cap,
            last_refill: now,
        }
    }

    fn burst_capacity(rate_bps: u64) -> f64 {
        // Allow ~200ms burst, minimum 4 KB so standard MTU packets always fit.
        ((rate_bps as f64) * 0.2).max(4096.0)
    }

    pub fn set_rate(&mut self, rate_bps: u64, now: Instant) {
        self.refill(now);
        self.rate_bps = rate_bps;
        self.capacity = Self::burst_capacity(rate_bps);
        if self.tokens > self.capacity {
            self.tokens = self.capacity;
        }
    }

    pub fn refill(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.last_refill).as_secs_f64();
        if elapsed > 0.0 {
            self.tokens = (self.tokens + elapsed * (self.rate_bps as f64)).min(self.capacity);
            self.last_refill = now;
        }
    }

    /// Returns true if `bytes` can be forwarded immediately, consuming tokens.
    /// `rate_bps == 0` means unlimited.
    pub fn try_consume(&mut self, bytes: u64, now: Instant) -> bool {
        if self.rate_bps == 0 {
            return true;
        }
        self.refill(now);
        let cost = bytes as f64;
        if self.tokens >= cost {
            self.tokens -= cost;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRule {
    pub process: String,
    pub exe_path: String,
    pub percent: u8,
    pub paused: bool,
    pub dl_bps: u64,
    pub ul_bps: u64,
}

struct AppState {
    exe_path: String,
    percent: u8,
    paused: bool,
    dl_bucket: TokenBucket,
    ul_bucket: TokenBucket,
    dl_bytes_window: u64,
    ul_bytes_window: u64,
    dl_bps: u64,
    ul_bps: u64,
    last_seen: Instant,
}

pub struct BandwidthManager {
    max_bps: u64,
    apps: HashMap<String, AppState>,
    last_tick: Instant,
}

impl BandwidthManager {
    pub fn new(max_bps: u64) -> Self {
        Self {
            max_bps: max_bps.max(10_000),
            apps: HashMap::new(),
            last_tick: Instant::now(),
        }
    }

    pub fn max_bps(&self) -> u64 {
        self.max_bps
    }

    pub fn set_max_mbps(&mut self, mbps: u64, now: Instant) {
        let new_max = (mbps.max(1)) * 125_000;
        self.max_bps = new_max;
        for app in self.apps.values_mut() {
            let eff = Self::effective_rate_bps(self.max_bps, app.percent, app.paused);
            app.dl_bucket.set_rate(eff, now);
            app.ul_bucket.set_rate(eff, now);
        }
    }

    /// Converts slider percent (0..=100) + pause flag into effective bytes/sec.
    /// Returns `0` when unlimited (100% and not paused).
    pub fn effective_rate_bps(max_bps: u64, percent: u8, paused: bool) -> u64 {
        if paused || percent == 0 {
            return SMART_PAUSE_FLOOR_BPS;
        }
        if percent >= 100 {
            return 0; // Unlimited
        }
        ((max_bps as u128 * percent as u128) / 100)
            .max(SMART_PAUSE_FLOOR_BPS as u128) as u64
    }

    pub fn ensure_app(&mut self, process: &str, exe_path: &str, now: Instant) {
        let key = process.to_ascii_lowercase();
        self.apps.entry(key).or_insert_with(|| AppState {
            exe_path: exe_path.to_string(),
            percent: 100,
            paused: false,
            dl_bucket: TokenBucket::new(0, now),
            ul_bucket: TokenBucket::new(0, now),
            dl_bytes_window: 0,
            ul_bytes_window: 0,
            dl_bps: 0,
            ul_bps: 0,
            last_seen: now,
        });
    }

    pub fn get_exe_path(&self, process: &str) -> String {
        let key = process.to_ascii_lowercase();
        self.apps
            .get(&key)
            .map(|a| a.exe_path.clone())
            .unwrap_or_default()
    }

    pub fn set_limit(&mut self, process: &str, percent: u8, paused: bool, now: Instant) {
        let key = process.to_ascii_lowercase();
        let clamped = percent.min(100);
        let eff = Self::effective_rate_bps(self.max_bps, clamped, paused);
        let entry = self.apps.entry(key).or_insert_with(|| AppState {
            exe_path: String::new(),
            percent: clamped,
            paused,
            dl_bucket: TokenBucket::new(eff, now),
            ul_bucket: TokenBucket::new(eff, now),
            dl_bytes_window: 0,
            ul_bytes_window: 0,
            dl_bps: 0,
            ul_bps: 0,
            last_seen: now,
        });
        entry.percent = clamped;
        entry.paused = paused;
        entry.dl_bucket.set_rate(eff, now);
        entry.ul_bucket.set_rate(eff, now);
        entry.last_seen = now;
    }

    /// Evaluates whether a packet for `process` should be forwarded now.
    pub fn allow_packet(&mut self, process: &str, exe_path: &str, bytes: u64, is_outbound: bool, now: Instant) -> bool {
        self.ensure_app(process, exe_path, now);
        let key = process.to_ascii_lowercase();
        let app = self.apps.get_mut(&key).unwrap();
        app.last_seen = now;
        if !exe_path.is_empty() && app.exe_path.is_empty() {
            app.exe_path = exe_path.to_string();
        }
        let allowed = if is_outbound {
            app.ul_bucket.try_consume(bytes, now)
        } else {
            app.dl_bucket.try_consume(bytes, now)
        };
        if allowed {
            if is_outbound {
                app.ul_bytes_window += bytes;
            } else {
                app.dl_bytes_window += bytes;
            }
        }
        allowed
    }

    /// Samples live throughput every >= 500ms.
    pub fn sample_rates(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.last_tick).as_secs_f64();
        if elapsed < 0.25 {
            return;
        }
        for app in self.apps.values_mut() {
            app.dl_bps = (app.dl_bytes_window as f64 / elapsed) as u64;
            app.ul_bps = (app.ul_bytes_window as f64 / elapsed) as u64;
            app.dl_bytes_window = 0;
            app.ul_bytes_window = 0;
        }
        self.last_tick = now;
    }

    pub fn snapshot(&mut self, now: Instant) -> Vec<AppRule> {
        self.sample_rates(now);
        let mut out: Vec<AppRule> = self
            .apps
            .iter()
            .map(|(k, v)| AppRule {
                process: k.clone(),
                exe_path: v.exe_path.clone(),
                percent: v.percent,
                paused: v.paused,
                dl_bps: v.dl_bps,
                ul_bps: v.ul_bps,
            })
            .collect();
        out.sort_by(|a, b| b.dl_bps.cmp(&a.dl_bps).then_with(|| a.process.cmp(&b.process)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn percent_and_smart_pause_math() {
        assert_eq!(BandwidthManager::effective_rate_bps(10_000_000, 100, false), 0);
        assert_eq!(BandwidthManager::effective_rate_bps(10_000_000, 10, false), 1_000_000);
        assert_eq!(
            BandwidthManager::effective_rate_bps(10_000_000, 50, true),
            SMART_PAUSE_FLOOR_BPS
        );
        assert_eq!(
            BandwidthManager::effective_rate_bps(10_000_000, 0, false),
            SMART_PAUSE_FLOOR_BPS
        );
    }

    #[test]
    fn token_bucket_enforces_limit_and_refills() {
        let t0 = Instant::now();
        let mut bucket = TokenBucket::new(10_000, t0); // 10 KB/s, burst 4096 B
        assert!(bucket.try_consume(4096, t0));
        assert!(!bucket.try_consume(1500, t0)); // Exhausted
        let t1 = t0 + Duration::from_millis(200); // +2000 B
        assert!(bucket.try_consume(1500, t1));
    }

    #[test]
    fn manager_tracks_and_limits_apps() {
        let t0 = Instant::now();
        let mut mgr = BandwidthManager::new(10_000_000);
        mgr.set_limit("chrome.exe", 100, true, t0);
        assert!(mgr.allow_packet("chrome.exe", "C:\\chrome.exe", 1500, false, t0));
        assert!(mgr.allow_packet("chrome.exe", "C:\\chrome.exe", 1500, false, t0));
        // Burst cap is 4096, so 3rd 1500B packet should be throttled
        assert!(!mgr.allow_packet("chrome.exe", "C:\\chrome.exe", 1500, false, t0));
    }
}
