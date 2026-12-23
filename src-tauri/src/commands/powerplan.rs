use serde::Serialize;
use std::{os::windows::process::CommandExt, process::Command};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) fn set_power_plan_native(id: &str) -> bool {
    Command::new("powercfg")
        .args(["/setactive", id])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success())
}

#[tauri::command]
pub fn set_power_plan(id: String) -> bool {
    set_power_plan_native(&id)
}

#[derive(Serialize)]
pub struct PowerPlan {
    pub(crate) id: String,
    name: String,
    pub(crate) active: bool,
}

#[tauri::command(async)]
pub fn get_power_plans() -> Vec<PowerPlan> {
    let Ok(out) = Command::new("powercfg")
        .arg("/list")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return vec![];
    };
    if !out.status.success() {
        return vec![];
    }
    let Ok(re) = regex::Regex::new(
        r"(?i)([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})\s+\(([^)]+)\)(\s+\*)?",
    ) else {
        return vec![];
    };
    let text = String::from_utf8_lossy(&out.stdout);
    re.captures_iter(&text)
        .map(|caps| PowerPlan {
            id: caps[1].to_string(),
            name: caps[2].to_string(),
            active: caps.get(3).is_some(),
        })
        .collect()
}
