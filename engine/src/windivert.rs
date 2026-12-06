use crate::limiter::BandwidthManager;
use crate::process_map::ProcessMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Parses IPv4 TCP/UDP packet header to extract `(proto, src_port, dst_port)`.
pub fn parse_ipv4_ports(packet: &[u8]) -> Option<(u8, u16, u16)> {
    if packet.len() < 20 {
        return None;
    }
    let version = packet[0] >> 4;
    if version != 4 {
        return None;
    }
    let ihl = ((packet[0] & 0x0F) as usize) * 4;
    let proto = packet[9];
    if (proto != 6 && proto != 17) || packet.len() < ihl + 4 {
        return None;
    }
    let src_port = u16::from_be_bytes([packet[ihl], packet[ihl + 1]]);
    let dst_port = u16::from_be_bytes([packet[ihl + 2], packet[ihl + 3]]);
    Some((proto, src_port, dst_port))
}

#[cfg(windows)]
mod win_driver {
    use super::*;
    use std::ffi::{c_void, CString};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct WinDivertAddress {
        pub timestamp: i64,
        pub layer_event_flags: u64,
        pub reserved: [u8; 64],
    }

    impl Default for WinDivertAddress {
        fn default() -> Self {
            Self {
                timestamp: 0,
                layer_event_flags: 0,
                reserved: [0u8; 64],
            }
        }
    }

    type FnOpen = unsafe extern "C" fn(*const i8, i32, i16, u64) -> *mut c_void;
    type FnRecv = unsafe extern "C" fn(*mut c_void, *mut u8, u32, *mut u32, *mut WinDivertAddress) -> i32;
    type FnSend = unsafe extern "C" fn(*mut c_void, *const u8, u32, *mut u32, *const WinDivertAddress) -> i32;
    type FnClose = unsafe extern "C" fn(*mut c_void) -> i32;

    pub struct WinDivertApi {
        open: FnOpen,
        recv: FnRecv,
        send: FnSend,
        close: FnClose,
    }

    impl WinDivertApi {
        pub unsafe fn load() -> Option<Self> {
            let lib_name = CString::new("WinDivert.dll").ok()?;
            let module = LoadLibraryA(lib_name.as_ptr() as *const u8);
            if module.is_null() {
                return None;
            }
            let open_ptr = GetProcAddress(module, b"WinDivertOpen\0".as_ptr())?;
            let recv_ptr = GetProcAddress(module, b"WinDivertRecv\0".as_ptr())?;
            let send_ptr = GetProcAddress(module, b"WinDivertSend\0".as_ptr())?;
            let close_ptr = GetProcAddress(module, b"WinDivertClose\0".as_ptr())?;

            Some(Self {
                open: std::mem::transmute(open_ptr),
                recv: std::mem::transmute(recv_ptr),
                send: std::mem::transmute(send_ptr),
                close: std::mem::transmute(close_ptr),
            })
        }

        pub fn run(
            &self,
            manager: Arc<Mutex<BandwidthManager>>,
            process_map: Arc<Mutex<ProcessMap>>,
        ) -> bool {
            let filter = CString::new("ip and (tcp or udp)").unwrap();
            let handle = unsafe { (self.open)(filter.as_ptr(), 0, 0, 0) };
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return false;
            }

            let mut packet = vec![0u8; 65535];
            let mut addr = WinDivertAddress::default();
            let mut recv_len: u32 = 0;

            loop {
                let ok = unsafe {
                    (self.recv)(
                        handle,
                        packet.as_mut_ptr(),
                        packet.len() as u32,
                        &mut recv_len,
                        &mut addr,
                    )
                };
                if ok == 0 {
                    break;
                }

                // Bit 16 of layer_event_flags in WinDivert 2.2 indicates Outbound (1) vs Inbound (0)
                let is_outbound = ((addr.layer_event_flags >> 16) & 1) == 1;
                let pkt = &packet[..recv_len as usize];
                let mut forward = true;

                if let Some((proto, src_port, dst_port)) = parse_ipv4_ports(pkt) {
                    let local_port = if is_outbound { src_port } else { dst_port };
                    let info = {
                        let map = process_map.lock().unwrap();
                        map.lookup(proto, local_port).cloned()
                    };
                    if let Some(proc_info) = info {
                        let mut mgr = manager.lock().unwrap();
                        forward = mgr.allow_packet(
                            &proc_info.name,
                            &proc_info.exe_path,
                            recv_len as u64,
                            is_outbound,
                            Instant::now(),
                        );
                    }
                }

                if forward {
                    let mut send_len = 0;
                    unsafe {
                        (self.send)(handle, pkt.as_ptr(), recv_len, &mut send_len, &addr);
                    }
                }
            }

            unsafe { (self.close)(handle) };
            true
        }
    }
}

/// Attempts to start the WinDivert packet shaping loop.
/// Returns `true` if WinDivert loaded and opened successfully, or `false` if unavailable
/// (e.g., WinDivert.dll missing or process not elevated).
pub fn try_start_driver(
    manager: Arc<Mutex<BandwidthManager>>,
    process_map: Arc<Mutex<ProcessMap>>,
) -> bool {
    #[cfg(windows)]
    {
        if let Some(api) = unsafe { win_driver::WinDivertApi::load() } {
            // Probe open in background thread; if WinDivertOpen fails (no admin), returns false.
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let started = api.run(manager, process_map);
                let _ = tx.send(started);
            });
            // If it immediately returned false within 150ms, driver failed to open.
            return rx.recv_timeout(Duration::from_millis(150)).unwrap_or(true);
        }
    }
    let _ = (manager, process_map);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipv4_tcp_ports() {
        let mut pkt = vec![0u8; 24];
        pkt[0] = 0x45; // IPv4, IHL=5 (20 bytes)
        pkt[9] = 6; // TCP
        pkt[20..22].copy_from_slice(&443u16.to_be_bytes());
        pkt[22..24].copy_from_slice(&51234u16.to_be_bytes());
        assert_eq!(parse_ipv4_ports(&pkt), Some((6, 443, 51234)));
    }
}
