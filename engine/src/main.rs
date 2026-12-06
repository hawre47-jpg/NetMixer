mod firewall;
mod ipc;
mod limiter;
mod process_map;
mod windivert;

use crate::limiter::{BandwidthManager, DEFAULT_MAX_BPS};
use crate::process_map::ProcessMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn main() {
    let manager = Arc::new(Mutex::new(BandwidthManager::new(DEFAULT_MAX_BPS)));
    let proc_map = Arc::new(Mutex::new(ProcessMap::default()));

    // Load persisted user rules from %APPDATA%\NetMixer\rules.json
    {
        let mut mgr = manager.lock().unwrap();
        mgr.load_from_path(&limiter::default_config_path(), Instant::now());
    }

    // Initial socket table scan
    {
        let mut map = proc_map.lock().unwrap();
        map.refresh();
        let mut mgr = manager.lock().unwrap();
        let now = Instant::now();
        for p in map.unique_processes() {
            mgr.ensure_app(&p.name, &p.exe_path, now);
        }
    }

    // Background process-to-socket refresher (every 1.5s)
    let map_ref = Arc::clone(&proc_map);
    let mgr_ref = Arc::clone(&manager);
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(1500));
        let procs = {
            let mut map = map_ref.lock().unwrap();
            map.refresh();
            map.unique_processes()
        };
        let mut mgr = mgr_ref.lock().unwrap();
        let now = Instant::now();
        for p in procs {
            mgr.ensure_app(&p.name, &p.exe_path, now);
        }
    });

    // Try starting WinDivert packet shaper
    let is_elevated = firewall::is_elevated();
    let driver_active = windivert::try_start_driver(Arc::clone(&manager), Arc::clone(&proc_map));
    if driver_active {
        eprintln!("[netmixer-engine] WinDivert packet shaper ACTIVE.");
    } else if is_elevated {
        eprintln!("[netmixer-engine] Elevated Firewall-Pause mode ACTIVE (WinDivert unavailable).");
    } else {
        eprintln!("[netmixer-engine] Not elevated; running in socket-monitor mode.");
    }

    #[cfg(windows)]
    ipc::run_named_pipe_server(manager, driver_active, is_elevated);

    #[cfg(not(windows))]
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}
