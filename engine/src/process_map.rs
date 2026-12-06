use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct SocketKey {
    pub proto: u8, // 6 = TCP, 17 = UDP
    pub local_port: u16,
}

#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub exe_path: String,
}

#[derive(Default)]
pub struct ProcessMap {
    sockets: HashMap<SocketKey, ProcessInfo>,
}

impl ProcessMap {
    pub fn lookup(&self, proto: u8, local_port: u16) -> Option<&ProcessInfo> {
        self.sockets.get(&SocketKey { proto, local_port })
    }

    /// Returns unique active processes currently owning TCP/UDP sockets.
    pub fn unique_processes(&self) -> Vec<ProcessInfo> {
        let mut by_name: HashMap<String, ProcessInfo> = HashMap::new();
        for info in self.sockets.values() {
            by_name
                .entry(info.name.to_ascii_lowercase())
                .or_insert_with(|| info.clone());
        }
        by_name.into_values().collect()
    }

    #[cfg(windows)]
    pub fn refresh(&mut self) {
        use windows_sys::Win32::Foundation::NO_ERROR;
        use windows_sys::Win32::NetworkManagement::IpHelper::{
            GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6TABLE_OWNER_PID,
            MIB_TCPTABLE_OWNER_PID, MIB_UDP6TABLE_OWNER_PID, MIB_UDPTABLE_OWNER_PID,
            TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
        };
        use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};

        let mut next: HashMap<SocketKey, ProcessInfo> = HashMap::new();
        let mut pid_cache: HashMap<u32, (String, String)> = HashMap::new();

        // 1. IPv4 TCP table
        let mut size: u32 = 0;
        unsafe {
            GetExtendedTcpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                AF_INET as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            );
        }
        if size > 0 {
            let mut buf = vec![0u8; size as usize];
            let res = unsafe {
                GetExtendedTcpTable(
                    buf.as_mut_ptr() as *mut _,
                    &mut size,
                    0,
                    AF_INET as u32,
                    TCP_TABLE_OWNER_PID_ALL,
                    0,
                )
            };
            if res == NO_ERROR {
                let table = unsafe { &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID) };
                let count = table.dwNumEntries as usize;
                let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
                for row in rows {
                    let port = u16::from_be(row.dwLocalPort as u16);
                    if port == 0 || row.dwOwningPid == 0 {
                        continue;
                    }
                    let (name, exe_path) = pid_cache
                        .entry(row.dwOwningPid)
                        .or_insert_with(|| query_process_name(row.dwOwningPid))
                        .clone();
                    if !name.is_empty() {
                        next.insert(
                            SocketKey {
                                proto: 6,
                                local_port: port,
                            },
                            ProcessInfo {
                                pid: row.dwOwningPid,
                                name,
                                exe_path,
                            },
                        );
                    }
                }
            }
        }

        // 2. IPv4 UDP table
        let mut udp_size: u32 = 0;
        unsafe {
            GetExtendedUdpTable(
                std::ptr::null_mut(),
                &mut udp_size,
                0,
                AF_INET as u32,
                UDP_TABLE_OWNER_PID,
                0,
            );
        }
        if udp_size > 0 {
            let mut buf = vec![0u8; udp_size as usize];
            let res = unsafe {
                GetExtendedUdpTable(
                    buf.as_mut_ptr() as *mut _,
                    &mut udp_size,
                    0,
                    AF_INET as u32,
                    UDP_TABLE_OWNER_PID,
                    0,
                )
            };
            if res == NO_ERROR {
                let table = unsafe { &*(buf.as_ptr() as *const MIB_UDPTABLE_OWNER_PID) };
                let count = table.dwNumEntries as usize;
                let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
                for row in rows {
                    let port = u16::from_be(row.dwLocalPort as u16);
                    if port == 0 || row.dwOwningPid == 0 {
                        continue;
                    }
                    let (name, exe_path) = pid_cache
                        .entry(row.dwOwningPid)
                        .or_insert_with(|| query_process_name(row.dwOwningPid))
                        .clone();
                    if !name.is_empty() {
                        next.insert(
                            SocketKey {
                                proto: 17,
                                local_port: port,
                            },
                            ProcessInfo {
                                pid: row.dwOwningPid,
                                name,
                                exe_path,
                            },
                        );
                    }
                }
            }
        }

        // 3. IPv6 TCP table
        let mut tcp6_size: u32 = 0;
        unsafe {
            GetExtendedTcpTable(
                std::ptr::null_mut(),
                &mut tcp6_size,
                0,
                AF_INET6 as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            );
        }
        if tcp6_size > 0 {
            let mut buf = vec![0u8; tcp6_size as usize];
            let res = unsafe {
                GetExtendedTcpTable(
                    buf.as_mut_ptr() as *mut _,
                    &mut tcp6_size,
                    0,
                    AF_INET6 as u32,
                    TCP_TABLE_OWNER_PID_ALL,
                    0,
                )
            };
            if res == NO_ERROR {
                let table = unsafe { &*(buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID) };
                let count = table.dwNumEntries as usize;
                let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
                for row in rows {
                    let port = u16::from_be(row.dwLocalPort as u16);
                    if port == 0 || row.dwOwningPid == 0 {
                        continue;
                    }
                    let (name, exe_path) = pid_cache
                        .entry(row.dwOwningPid)
                        .or_insert_with(|| query_process_name(row.dwOwningPid))
                        .clone();
                    if !name.is_empty() {
                        next.insert(
                            SocketKey {
                                proto: 6,
                                local_port: port,
                            },
                            ProcessInfo {
                                pid: row.dwOwningPid,
                                name,
                                exe_path,
                            },
                        );
                    }
                }
            }
        }

        // 4. IPv6 UDP table
        let mut udp6_size: u32 = 0;
        unsafe {
            GetExtendedUdpTable(
                std::ptr::null_mut(),
                &mut udp6_size,
                0,
                AF_INET6 as u32,
                UDP_TABLE_OWNER_PID,
                0,
            );
        }
        if udp6_size > 0 {
            let mut buf = vec![0u8; udp6_size as usize];
            let res = unsafe {
                GetExtendedUdpTable(
                    buf.as_mut_ptr() as *mut _,
                    &mut udp6_size,
                    0,
                    AF_INET6 as u32,
                    UDP_TABLE_OWNER_PID,
                    0,
                )
            };
            if res == NO_ERROR {
                let table = unsafe { &*(buf.as_ptr() as *const MIB_UDP6TABLE_OWNER_PID) };
                let count = table.dwNumEntries as usize;
                let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
                for row in rows {
                    let port = u16::from_be(row.dwLocalPort as u16);
                    if port == 0 || row.dwOwningPid == 0 {
                        continue;
                    }
                    let (name, exe_path) = pid_cache
                        .entry(row.dwOwningPid)
                        .or_insert_with(|| query_process_name(row.dwOwningPid))
                        .clone();
                    if !name.is_empty() {
                        next.insert(
                            SocketKey {
                                proto: 17,
                                local_port: port,
                            },
                            ProcessInfo {
                                pid: row.dwOwningPid,
                                name,
                                exe_path,
                            },
                        );
                    }
                }
            }
        }

        self.sockets = next;
    }

    #[cfg(not(windows))]
    pub fn refresh(&mut self) {}
}

#[cfg(windows)]
fn query_process_name(pid: u32) -> (String, String) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return (String::new(), String::new());
    }
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    unsafe { CloseHandle(handle) };
    if ok == 0 || len == 0 {
        return (String::new(), String::new());
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    let name = Path::new(&full)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    (name, full)
}
