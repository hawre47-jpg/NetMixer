use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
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
    auto_max: bool,
    observed_peak_bps: u64,
    apps: HashMap<String, AppState>,
    last_tick: Instant,
}

impl BandwidthManager {
    pub fn new(max_bps: u64) -> Self {
        Self {
            max_bps: max_bps.max(10_000),
            auto_max: true,
            observed_peak_bps: 0,
            apps: HashMap::new(),
            last_tick: Instant::now(),
        }
    }

    pub fn max_bps(&self) -> u64 {
        self.max_bps
    }

    pub fn is_auto_max(&self) -> bool {
        self.auto_max
    }

    /// Sets manual max Mbps, or `0` to enable automatic peak detection.
    pub fn set_max_mbps(&mut self, mbps: u64, now: Instant) {
        if mbps == 0 {
            self.auto_max = true;
            if self.observed_peak_bps > 0 {
                self.max_bps = self.observed_peak_bps.max(1_250_000);
            }
        } else {
            self.auto_max = false;
            self.max_bps = mbps * 125_000;
        }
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

    /// Samples live throughput every >= 250ms and updates Auto-Peak max_bps.
    pub fn sample_rates(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.last_tick).as_secs_f64();
        if elapsed < 0.25 {
            return;
        }
        let mut total_dl_bps: u64 = 0;
        for app in self.apps.values_mut() {
            app.dl_bps = (app.dl_bytes_window as f64 / elapsed) as u64;
            app.ul_bps = (app.ul_bytes_window as f64 / elapsed) as u64;
            total_dl_bps += app.dl_bps;
            app.dl_bytes_window = 0;
            app.ul_bytes_window = 0;
        }
        if self.auto_max && total_dl_bps > self.observed_peak_bps && total_dl_bps >= 250_000 {
            self.observed_peak_bps = total_dl_bps;
            self.max_bps = self.observed_peak_bps;
            for app in self.apps.values_mut() {
                if app.percent < 100 && !app.paused {
                    let eff = Self::effective_rate_bps(self.max_bps, app.percent, app.paused);
                    app.dl_bucket.set_rate(eff, now);
                    app.ul_bucket.set_rate(eff, now);
                }
            }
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedRule {
    pub process: String,
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PersistedConfig {
    pub max_mbps: u64, // 0 = Auto
    pub rules: Vec<SavedRule>,
}

pub fn default_config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("NetMixer").join("rules.json")
}

impl BandwidthManager {
    pub fn save_to_path(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let cfg = PersistedConfig {
            max_mbps: if self.auto_max { 0 } else { self.max_bps / 125_000 },
            rules: self
                .apps
                .iter()
                .filter(|(_, v)| v.percent < 100)
                .map(|(k, v)| SavedRule {
                    process: k.clone(),
                    percent: v.percent,
                })
                .collect(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&cfg) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn load_from_path(&mut self, path: &Path, now: Instant) {
        let Ok(content) = std::fs::read_to_string(path) else { return };
        let Ok(cfg) = serde_json::from_str::<PersistedConfig>(&content) else { return };
        self.set_max_mbps(cfg.max_mbps, now);
        for rule in cfg.rules {
            self.set_limit(&rule.process, rule.percent, false, now);
        }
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

    #[test]
    fn auto_max_tracks_observed_peak_and_toggles() {
        let t0 = Instant::now();
        let mut mgr = BandwidthManager::new(DEFAULT_MAX_BPS);
        assert!(mgr.is_auto_max());

        // Simulate 5 MB/s download in 1 second
        mgr.allow_packet("idm.exe", "", 5_000_000, false, t0);
        mgr.sample_rates(t0 + Duration::from_secs(1));
        assert!(mgr.max_bps() >= 4_900_000 && mgr.max_bps() <= 5_100_000);

        mgr.set_max_mbps(50, t0 + Duration::from_secs(1));
        assert!(!mgr.is_auto_max());
        assert_eq!(mgr.max_bps(), 50 * 125_000);

        mgr.set_max_mbps(0, t0 + Duration::from_secs(1));
        assert!(mgr.is_auto_max());
    }

    #[test]
    fn persists_and_reloads_rules() {
        let t0 = Instant::now();
        let path = std::env::temp_dir().join("netmixer_test_rules.json");
        let _ = std::fs::remove_file(&path);

        let mut mgr = BandwidthManager::new(DEFAULT_MAX_BPS);
        mgr.set_max_mbps(50, t0);
        mgr.set_limit("steam.exe", 15, true, t0);
        mgr.save_to_path(&path);

        let mut mgr2 = BandwidthManager::new(DEFAULT_MAX_BPS);
        mgr2.load_from_path(&path, t0);
        assert!(!mgr2.is_auto_max());
        assert_eq!(mgr2.max_bps(), 50 * 125_000);
        let snap = mgr2.snapshot(t0);
        let steam = snap.iter().find(|a| a.process == "steam.exe").unwrap();
        assert_eq!(steam.percent, 15);
        assert!(!steam.paused); // Safe reset on startup
        let _ = std::fs::remove_file(&path);
    }
}
