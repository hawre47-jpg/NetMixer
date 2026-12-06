use crate::firewall;
use crate::limiter::{AppRule, BandwidthManager};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const PIPE_NAME: &str = r"\\.\pipe\netmixer-ipc";

#[derive(Debug, Deserialize)]
pub struct IpcRequest {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct IpcResponse {
    pub id: u64,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct StatsPayload {
    pub max_bps: u64,
    pub auto_max: bool,
    pub driver_active: bool,
    pub is_elevated: bool,
    pub apps: Vec<AppRule>,
}

#[derive(Debug, Deserialize)]
struct SetLimitParams {
    process: String,
    percent: u8,
    paused: bool,
}

#[derive(Debug, Deserialize)]
struct SetMaxBandwidthParams {
    mbps: u64,
}

pub fn dispatch_request(
    req: IpcRequest,
    manager: &Arc<Mutex<BandwidthManager>>,
    driver_active: bool,
    is_elevated: bool,
) -> IpcResponse {
    let now = Instant::now();
    match req.method.as_str() {
        "ping" => IpcResponse {
            id: req.id,
            ok: true,
            result: Some(serde_json::json!({ "pong": true, "driver_active": driver_active, "is_elevated": is_elevated })),
            error: None,
        },
        "get_stats" => {
            let mut mgr = manager.lock().unwrap();
            let snapshot = mgr.snapshot(now);
            let payload = StatsPayload {
                max_bps: mgr.max_bps(),
                auto_max: mgr.is_auto_max(),
                driver_active,
                is_elevated,
                apps: snapshot,
            };
            IpcResponse {
                id: req.id,
                ok: true,
                result: Some(serde_json::to_value(payload).unwrap()),
                error: None,
            }
        }
        "set_limit" => match serde_json::from_value::<SetLimitParams>(req.params) {
            Ok(p) => {
                let exe_path = {
                    let mut mgr = manager.lock().unwrap();
                    mgr.set_limit(&p.process, p.percent, p.paused, now);
                    mgr.save_to_path(&crate::limiter::default_config_path());
                    mgr.get_exe_path(&p.process)
                };
                if !driver_active && is_elevated {
                    let should_block = p.paused || p.percent == 0;
                    let _ = firewall::set_app_blocked(&p.process, &exe_path, should_block);
                }
                IpcResponse {
                    id: req.id,
                    ok: true,
                    result: Some(serde_json::json!({ "updated": p.process })),
                    error: None,
                }
            }
            Err(e) => IpcResponse {
                id: req.id,
                ok: false,
                result: None,
                error: Some(format!("invalid params: {e}")),
            },
        },
        "set_max_bandwidth" => match serde_json::from_value::<SetMaxBandwidthParams>(req.params) {
            Ok(p) => {
                let mut mgr = manager.lock().unwrap();
                mgr.set_max_mbps(p.mbps, now);
                mgr.save_to_path(&crate::limiter::default_config_path());
                IpcResponse {
                    id: req.id,
                    ok: true,
                    result: Some(serde_json::json!({ "max_bps": mgr.max_bps() })),
                    error: None,
                }
            }
            Err(e) => IpcResponse {
                id: req.id,
                ok: false,
                result: None,
                error: Some(format!("invalid params: {e}")),
            },
        },
        "cleanup" => {
            firewall::cleanup_all_rules();
            IpcResponse {
                id: req.id,
                ok: true,
                result: Some(serde_json::json!({ "cleaned": true })),
                error: None,
            }
        }
        other => IpcResponse {
            id: req.id,
            ok: false,
            result: None,
            error: Some(format!("unknown method: {other}")),
        },
    }
}

#[cfg(windows)]
pub fn run_named_pipe_server(
    manager: Arc<Mutex<BandwidthManager>>,
    driver_active: bool,
    is_elevated: bool,
) {
    use std::ffi::OsStr;
    use std::io::{BufRead, BufReader, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
    };

    #[link(name = "kernel32")]
    extern "system" {
        fn ConnectNamedPipe(hNamedPipe: HANDLE, lpOverlapped: *mut std::ffi::c_void) -> i32;
    }

    let pipe_wide: Vec<u16> = OsStr::new(PIPE_NAME).encode_wide().chain(Some(0)).collect();

    loop {
        let handle = unsafe {
            CreateNamedPipeW(
                pipe_wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                16,
                65536,
                65536,
                0,
                std::ptr::null(),
            )
        };

        if handle == INVALID_HANDLE_VALUE {
            std::thread::sleep(std::time::Duration::from_millis(250));
            continue;
        }

        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) };
        if connected == 0 {
            let err = std::io::Error::last_os_error();
            // ERROR_PIPE_CONNECTED (535) means client connected before ConnectNamedPipe
            if err.raw_os_error() != Some(535) {
                unsafe { CloseHandle(handle) };
                continue;
            }
        }

        let mgr = Arc::clone(&manager);
        let file = unsafe { std::fs::File::from_raw_handle(handle as _) };
        std::thread::spawn(move || {
            let mut writer = file.try_clone().unwrap();
            let reader = BufReader::new(file);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let resp = match serde_json::from_str::<IpcRequest>(trimmed) {
                    Ok(req) => dispatch_request(req, &mgr, driver_active, is_elevated),
                    Err(e) => IpcResponse {
                        id: 0,
                        ok: false,
                        result: None,
                        error: Some(format!("bad json: {e}")),
                    },
                };
                if let Ok(mut json) = serde_json::to_string(&resp) {
                    json.push('\n');
                    if writer.write_all(json.as_bytes()).is_err() {
                        break;
                    }
                    let _ = writer.flush();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limiter::DEFAULT_MAX_BPS;

    #[test]
    fn ipc_dispatch_set_limit_and_get_stats() {
        let mgr = Arc::new(Mutex::new(BandwidthManager::new(DEFAULT_MAX_BPS)));
        let req = IpcRequest {
            id: 1,
            method: "set_limit".into(),
            params: serde_json::json!({"process": "discord.exe", "percent": 25, "paused": false}),
        };
        let resp = dispatch_request(req, &mgr, false, false);
        assert!(resp.ok);

        let stats_req = IpcRequest {
            id: 2,
            method: "get_stats".into(),
            params: serde_json::Value::Null,
        };
        let stats_resp = dispatch_request(stats_req, &mgr, false, false);
        assert!(stats_resp.ok);
        let result = stats_resp.result.unwrap();
        let apps = result["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0]["process"], "discord.exe");
        assert_eq!(apps[0]["percent"], 25);
    }
}
