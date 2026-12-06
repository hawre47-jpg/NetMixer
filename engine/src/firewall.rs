use std::collections::HashSet;
use std::process::Command;
use std::sync::Mutex;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

static BLOCKED_RULES: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn track_rule(rule: &str, add: bool) {
    if let Ok(mut guard) = BLOCKED_RULES.lock() {
        let set = guard.get_or_insert_with(HashSet::new);
        if add {
            set.insert(rule.to_string());
        } else {
            set.remove(rule);
        }
    }
}

/// Removes every NetMixer_Pause_* firewall rule created during this session.
pub fn cleanup_all_rules() {
    let rules: Vec<String> = if let Ok(mut guard) = BLOCKED_RULES.lock() {
        guard
            .as_mut()
            .map(|s| s.drain().collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    #[cfg(windows)]
    {
        for r in rules {
            let _ = Command::new("netsh")
                .args(["advfirewall", "firewall", "delete", "rule", &format!("name={r}")])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = rules;
    }
}

/// Checks if the current process is running with Administrator privileges.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("net");
        cmd.args(["session"]).creation_flags(CREATE_NO_WINDOW);
        if let Ok(output) = cmd.output() {
            return output.status.success();
        }
    }
    false
}

pub fn rule_name(process: &str, dir: &str) -> String {
    let clean: String = process
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
        .collect();
    format!("NetMixer_Pause_{clean}_{dir}")
}

/// Blocks or unblocks an executable's internet traffic via built-in Windows Firewall.
/// Used as a zero-driver fallback for Pause when WinDivert64.sys is unavailable.
pub fn set_app_blocked(process: &str, exe_path: &str, blocked: bool) -> bool {
    #[cfg(windows)]
    {
        let out_rule = rule_name(process, "out");
        let in_rule = rule_name(process, "in");

        // Always remove existing rules first to keep state idempotent
        for r in [&out_rule, &in_rule] {
            let _ = Command::new("netsh")
                .args(["advfirewall", "firewall", "delete", "rule", &format!("name={r}")])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            track_rule(r, false);
        }

        if !blocked {
            return true;
        }

        if exe_path.is_empty() {
            return false;
        }

        let mut ok_all = true;
        for (r, dir) in [(&out_rule, "out"), (&in_rule, "in")] {
            let res = Command::new("netsh")
                .args([
                    "advfirewall",
                    "firewall",
                    "add",
                    "rule",
                    &format!("name={r}"),
                    &format!("dir={dir}"),
                    "action=block",
                    &format!("program={exe_path}"),
                    "enable=yes",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            if res.map(|o| o.status.success()).unwrap_or(false) {
                track_rule(r, true);
            } else {
                ok_all = false;
            }
        }
        return ok_all;
    }
    #[cfg(not(windows))]
    {
        let _ = (process, exe_path, blocked);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_name_sanitizes_process() {
        assert_eq!(rule_name("chrome.exe", "out"), "NetMixer_Pause_chrome.exe_out");
        assert_eq!(rule_name("my app!.exe", "in"), "NetMixer_Pause_my_app_.exe_in");
    }
}
