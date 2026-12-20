use crate::capabilities::{CapabilityState, DoctorReport};
use crate::project::{InitResult, StatusReport};

fn state_label(state: CapabilityState) -> &'static str {
    match state {
        CapabilityState::Available => "available",
        CapabilityState::Active => "active",
        CapabilityState::Unsupported => "unsupported",
        CapabilityState::Misconfigured => "misconfigured",
        CapabilityState::Failed => "failed",
        CapabilityState::ExplicitlyDisabled => "disabled",
    }
}

pub fn render_doctor(report: &DoctorReport) -> String {
    let mut out = String::new();
    out.push_str(&format!("Lifeline Doctor (v{})\n", report.version));
    out.push_str(&format!(
        "  Platform: {} ({}){}\n",
        report.os,
        report.arch,
        if report.is_wsl { " [WSL]" } else { "" }
    ));
    match &report.git_version {
        Some(v) => out.push_str(&format!("  [OK]   Git: {v}\n")),
        None => out.push_str("  [N/A]  Git: not found on PATH\n"),
    }
    out.push_str(&format!(
        "  [INFO] Terminal: tty={}, NO_COLOR={}\n",
        report.terminal.stdout_is_tty, report.terminal.no_color_env
    ));
    out.push_str("\nIsolation capabilities (probed, not enforced):\n");
    for cap in &report.isolation {
        out.push_str(&format!(
            "  [{}] {}: {} (enforced={})\n",
            state_label(cap.state),
            cap.name,
            cap.detail,
            cap.enforced
        ));
    }
    out.push_str("\nDetected AI coding agents:\n");
    for agent in &report.agents {
        let marker = if agent.detected { "[OK] " } else { "[N/A]" };
        out.push_str(&format!("  {marker} {} ({})\n", agent.name, agent.binary));
    }
    out.push_str(&format!("\nNote: {}\n", report.note));
    out
}

pub fn render_init(res: &InitResult) -> String {
    if res.already_initialized {
        format!(
            "[INFO] Lifeline is already initialized in {}\n       Existing configuration preserved (schema v{}).\n",
            res.project_root.display(),
            res.schema_version
        )
    } else {
        format!(
            "[OK] Initialized Lifeline in {}\n     Metadata directory: {}\n     Schema version: v{}\n",
            res.project_root.display(),
            res.lifeline_dir.display(),
            res.schema_version
        )
    }
}

pub fn render_status(report: &StatusReport) -> String {
    if !report.initialized {
        return format!(
            "[INFO] Lifeline is not initialized in {}\n       Run `lifeline init` to set up local metadata.\n",
            report.project_root.display()
        );
    }
    let mut out = String::new();
    out.push_str("[OK] Lifeline project initialized\n");
    out.push_str(&format!(
        "  Root:        {}\n",
        report.project_root.display()
    ));
    if let Some(id) = &report.project_id {
        out.push_str(&format!("  Project ID:  {id}\n"));
    }
    if let Some(v) = report.schema_version {
        out.push_str(&format!("  Schema:      v{v}\n"));
    }
    out.push_str(&format!(
        "  Storage:     {}\n",
        if report.storage_ready {
            "ready"
        } else {
            "missing"
        }
    ));
    out.push_str(&format!("  Checkpoints: {}\n", report.checkpoint_count));
    out.push_str(&format!("  Sessions:    {}\n", report.session_count));
    if let Some(count) = report.exclusion_count {
        out.push_str(&format!("  Exclusions:  {count} configured pattern(s)\n"));
    }
    out.push_str("  Protection:  none active (Milestone 1 foundation)\n");
    out
}
