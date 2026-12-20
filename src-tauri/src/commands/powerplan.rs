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
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let (id, tail) = line
                .trim()
                .strip_prefix("Power Scheme GUID:")?
                .trim()
                .split_once(' ')?;
            let tail = tail.trim();
            let (tail, active) = tail
                .strip_suffix('*')
                .map_or((tail, false), |t| (t.trim(), true));
            let name = tail
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .unwrap_or(tail)
                .trim();
            Some(PowerPlan {
                id: id.into(),
                name: name.into(),
                active,
            })
        })
        .collect()
}
