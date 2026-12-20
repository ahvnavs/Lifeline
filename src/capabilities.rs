use serde::Serialize;
use std::env;
use std::io::IsTerminal;
use std::path::Path;
use std::process::Command;

/// Explicit 6-state capability model defined in `docs/security/isolation-model.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityState {
    Available,
    #[allow(dead_code)]
    Active,
    Unsupported,
    #[allow(dead_code)]
    Misconfigured,
    #[allow(dead_code)]
    Failed,
    #[allow(dead_code)]
    ExplicitlyDisabled,
}

#[derive(Debug, Clone, Serialize)]
pub struct CapabilityInfo {
    pub name: &'static str,
    pub state: CapabilityState,
    pub enforced: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TerminalInfo {
    pub stdout_is_tty: bool,
    pub no_color_env: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentInfo {
    pub name: &'static str,
    pub binary: &'static str,
    pub detected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorReport {
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub is_wsl: bool,
    pub git_version: Option<String>,
    pub terminal: TerminalInfo,
    pub isolation: Vec<CapabilityInfo>,
    pub agents: Vec<AgentInfo>,
    pub note: &'static str,
}

pub fn probe_all() -> DoctorReport {
    let is_wsl = detect_wsl();
    let git_version = detect_git_version();
    let terminal = TerminalInfo {
        stdout_is_tty: std::io::stdout().is_terminal(),
        no_color_env: env::var_os("NO_COLOR").is_some(),
    };
    let isolation = probe_isolation();
    let agents = probe_agents();

    DoctorReport {
        version: env!("CARGO_PKG_VERSION"),
        os: env::consts::OS,
        arch: env::consts::ARCH,
        is_wsl,
        git_version,
        terminal,
        isolation,
        agents,
        note: "Detected capabilities are NOT actively enforced by Milestone 1.",
    }
}

fn detect_wsl() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(version) = std::fs::read_to_string("/proc/version") {
            let lower = version.to_ascii_lowercase();
            return lower.contains("microsoft") || lower.contains("wsl");
        }
        false
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

fn detect_git_version() -> Option<String> {
    let output = Command::new("git").arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn command_exists(name: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return true;
        }
        #[cfg(windows)]
        {
            if dir.join(format!("{name}.exe")).is_file()
                || dir.join(format!("{name}.cmd")).is_file()
            {
                return true;
            }
        }
    }
    false
}

fn probe_isolation() -> Vec<CapabilityInfo> {
    let mut list = Vec::new();

    #[cfg(target_os = "linux")]
    {
        let landlock_header = Path::new("/usr/include/linux/landlock.h").exists();
        list.push(CapabilityInfo {
            name: "landlock",
            state: if landlock_header {
                CapabilityState::Available
            } else {
                CapabilityState::Unsupported
            },
            enforced: false,
            detail: if landlock_header {
                "Kernel header present (runtime ABI probe planned for Milestone 4)".to_string()
            } else {
                "Kernel header not detected".to_string()
            },
        });

        let seccomp_header = Path::new("/usr/include/linux/seccomp.h").exists();
        list.push(CapabilityInfo {
            name: "seccomp",
            state: if seccomp_header {
                CapabilityState::Available
            } else {
                CapabilityState::Unsupported
            },
            enforced: false,
            detail: if seccomp_header {
                "Kernel header present (not enforced in Milestone 1)".to_string()
            } else {
                "Kernel header not detected".to_string()
            },
        });

        for (name, bin) in [
            ("bubblewrap", "bwrap"),
            ("firejail", "firejail"),
            ("docker", "docker"),
            ("podman", "podman"),
        ] {
            let found = command_exists(bin);
            list.push(CapabilityInfo {
                name,
                state: if found {
                    CapabilityState::Available
                } else {
                    CapabilityState::Unsupported
                },
                enforced: false,
                detail: if found {
                    format!("{bin} executable found on PATH")
                } else {
                    format!("{bin} not installed or not on PATH")
                },
            });
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = Path::new("");
        list.push(CapabilityInfo {
            name: "os_sandbox",
            state: CapabilityState::Unsupported,
            enforced: false,
            detail: "Platform-specific isolation backend not yet implemented".to_string(),
        });
    }

    list
}

fn probe_agents() -> Vec<AgentInfo> {
    let candidates = [
        ("OpenAI Codex", "codex"),
        ("Google Antigravity", "agy"),
        ("Claude Code", "claude"),
        ("Gemini CLI", "gemini"),
        ("Cursor", "cursor"),
    ];
    candidates
        .into_iter()
        .map(|(name, binary)| AgentInfo {
            name,
            binary,
            detected: command_exists(binary),
        })
        .collect()
}
