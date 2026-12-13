use std::collections::HashSet;

use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState};
use serde::{Deserialize, Serialize};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::error::AppError;

const PROTECTED_PROCESS_NAMES: &[&str] = &[
    "",
    "system",
    "system idle process",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "winlogon.exe",
    "explorer.exe",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortEntry {
    pub protocol: String,
    pub local_addr: String,
    pub port: u16,
    pub state: String,
    pub pid: u32,
    pub process_name: String,
    pub exe_path: Option<String>,
    pub is_protected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KillProcessResponse {
    pub pid: u32,
    pub process_name: String,
    pub killed: bool,
}

pub fn is_protected_process(pid: u32, process_name: &str) -> bool {
    if pid <= 4 || pid == std::process::id() {
        return true;
    }
    let normalized = process_name.trim().to_ascii_lowercase();
    PROTECTED_PROCESS_NAMES.contains(&normalized.as_str())
}

pub fn list_local_ports_sync(
    protocol_filter: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<PortEntry>, AppError> {
    let filter_norm = protocol_filter
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    if let Some(ref proto) = filter_norm {
        if !matches!(proto.as_str(), "all" | "tcp" | "udp") {
            return Err(AppError::Validation(
                "protocol filter must be 'all', 'tcp', or 'udp'".to_string(),
            ));
        }
    }

    let search_norm = search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let af_flags = AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6;
    let proto_flags = match filter_norm.as_deref() {
        Some("tcp") => ProtocolFlags::TCP,
        Some("udp") => ProtocolFlags::UDP,
        _ => ProtocolFlags::TCP | ProtocolFlags::UDP,
    };

    let sockets = get_sockets_info(af_flags, proto_flags)
        .map_err(|err| AppError::External(format!("failed to enumerate local sockets: {err}")))?;

    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );

    let mut entries = Vec::new();
    let mut seen: HashSet<(String, String, u16, u32)> = HashSet::new();

    for socket in sockets {
        let (protocol, local_addr, port, state) = match socket.protocol_socket_info {
            ProtocolSocketInfo::Tcp(tcp) => {
                if tcp.state != TcpState::Listen {
                    continue;
                }
                (
                    "TCP".to_string(),
                    tcp.local_addr.to_string(),
                    tcp.local_port,
                    "LISTEN".to_string(),
                )
            }
            ProtocolSocketInfo::Udp(udp) => (
                "UDP".to_string(),
                udp.local_addr.to_string(),
                udp.local_port,
                "UDP".to_string(),
            ),
        };

        if socket.associated_pids.is_empty() {
            let key = (protocol.clone(), local_addr.clone(), port, 0);
            if seen.insert(key) {
                entries.push(PortEntry {
                    protocol,
                    local_addr,
                    port,
                    state,
                    pid: 0,
                    process_name: "System / Unknown".to_string(),
                    exe_path: None,
                    is_protected: true,
                });
            }
            continue;
        }

        for pid in socket.associated_pids {
            let key = (protocol.clone(), local_addr.clone(), port, pid);
            if !seen.insert(key) {
                continue;
            }

            let (process_name, exe_path) = match sys.process(Pid::from_u32(pid)) {
                Some(proc_info) => (
                    proc_info.name().to_string_lossy().into_owned(),
                    proc_info.exe().map(|path| path.display().to_string()),
                ),
                None => ("Unknown".to_string(), None),
            };

            let is_protected = is_protected_process(pid, &process_name);
            entries.push(PortEntry {
                protocol: protocol.clone(),
                local_addr: local_addr.clone(),
                port,
                state: state.clone(),
                pid,
                process_name,
                exe_path,
                is_protected,
            });
        }
    }

    if let Some(ref query) = search_norm {
        entries.retain(|entry| {
            entry.port.to_string().contains(query)
                || entry.pid.to_string().contains(query)
                || entry.process_name.to_ascii_lowercase().contains(query)
                || entry.local_addr.to_ascii_lowercase().contains(query)
                || entry
                    .exe_path
                    .as_deref()
                    .map(|p| p.to_ascii_lowercase().contains(query))
                    .unwrap_or(false)
        });
    }

    entries.sort_by(|a, b| {
        a.port
            .cmp(&b.port)
            .then_with(|| a.protocol.cmp(&b.protocol))
            .then_with(|| a.pid.cmp(&b.pid))
    });

    Ok(entries)
}

pub fn kill_process_sync(pid: u32) -> Result<KillProcessResponse, AppError> {
    if pid <= 4 || pid == std::process::id() {
        return Err(AppError::Validation(format!(
            "PID {pid} is protected and cannot be terminated from DevBox."
        )));
    }

    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());

    let process = sys
        .process(Pid::from_u32(pid))
        .ok_or_else(|| AppError::NotFound(format!("process with PID {pid} was not found")))?;

    let process_name = process.name().to_string_lossy().into_owned();
    if is_protected_process(pid, &process_name) {
        return Err(AppError::Validation(format!(
            "Process '{process_name}' (PID {pid}) is protected and cannot be terminated."
        )));
    }

    if !process.kill() {
        return Err(AppError::External(format!(
            "OS denied terminating '{process_name}' (PID {pid}); elevated privileges may be required."
        )));
    }

    Ok(KillProcessResponse {
        pid,
        process_name,
        killed: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn protected_process_guard_blocks_system_and_self_pids() {
        assert!(is_protected_process(0, "System Idle Process"));
        assert!(is_protected_process(4, "System"));
        assert!(is_protected_process(std::process::id(), "devbox.exe"));
        assert!(is_protected_process(1200, "lsass.exe"));
        assert!(is_protected_process(1400, "SVCHOST.EXE"));
        assert!(!is_protected_process(42424, "node.exe"));
    }

    #[test]
    fn list_local_ports_finds_bound_test_tcp_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test listener");
        let bound_port = listener.local_addr().expect("local addr").port();

        let entries = list_local_ports_sync(Some("tcp"), Some(&bound_port.to_string()))
            .expect("list ports succeeds");

        let found = entries
            .iter()
            .find(|entry| entry.port == bound_port && entry.protocol == "TCP");
        assert!(
            found.is_some(),
            "expected bound test port {bound_port} in port list"
        );
        if let Some(entry) = found {
            assert_eq!(entry.pid, std::process::id());
            assert!(entry.is_protected);
        }

        drop(listener);
    }
}
