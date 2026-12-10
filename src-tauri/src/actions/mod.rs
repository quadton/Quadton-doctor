//! Everything that changes the system. Each function runs only after the user
//! pressed a button and confirmed in the UI.

pub mod clean;
pub mod explorer;
pub mod process;

use quadton_core::FixInfo;

pub fn fixes(is_admin: bool) -> Vec<FixInfo> {
    let fix = |id: &str, title: &str, summary: &str, requires_admin: bool| FixInfo {
        id: id.to_string(),
        title: title.to_string(),
        summary: summary.to_string(),
        requires_admin,
        needs_admin: requires_admin && !is_admin,
    };

    vec![
        fix(
            "clean_temp",
            "Clear temporary files",
            "Deletes the temporary files listed after a scan. Files in use are skipped.",
            false,
        ),
        fix(
            "startup",
            "Open startup settings",
            "Opens the Windows page where you decide which apps start with Windows.",
            false,
        ),
        fix(
            "power_high",
            "Use High performance",
            "Changes the Windows power plan to High performance.",
            true,
        ),
        fix(
            "power_balanced",
            "Use Balanced",
            "Changes the Windows power plan back to Balanced.",
            true,
        ),
        fix(
            "restart_explorer",
            "Restart Explorer",
            "Restarts the Windows desktop and taskbar. The taskbar will blink.",
            false,
        ),
        fix(
            "end_task",
            "End a task",
            "Closes one process or a whole app. You pick it on the Processes page.",
            true,
        ),
    ]
}
