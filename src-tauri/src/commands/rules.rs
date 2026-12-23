use std::{
    collections::{HashMap, HashSet},
    ffi::c_void,
    time::Duration,
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri_plugin_store::StoreExt;
use windows::Win32::{
    Foundation::HANDLE,
    System::Threading::{
        ProcessMemoryPriority, ProcessPowerThrottling, SetPriorityClass, SetProcessAffinityMask,
        SetProcessPriorityBoost, MEMORY_PRIORITY, MEMORY_PRIORITY_INFORMATION,
        PROCESS_CREATION_FLAGS,
    },
};

use super::{
    powerplan::{get_power_plans, set_power_plan_native},
    process::{on_proc, throttling, update, EFFICIENCY_FLAG},
};

const IO_CLASS: u32 = 33;

#[link(name = "ntdll")]
extern "system" {
    fn NtSetInformationProcess(h: HANDLE, class: u32, info: *mut c_void, len: u32) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTSetProcessSchedulingPriorityClass(h: HANDLE, class: i32) -> i32;
}

pub(crate) fn apply_rule_native(pid: u32, rule: &str, value: &str) -> bool {
    let label = |table: &[(&str, u32)]| table.iter().find(|e| e.0 == value).map(|e| e.1);
    let on = value == "true";
    match rule {
        "cpu_priority" => label(&[
            ("realtime", 0x100),
            ("high", 0x80),
            ("abovenormal", 0x8000),
            ("normal", 0x20),
            ("belownormal", 0x4000),
            ("idle", 0x40),
        ])
        .is_some_and(|c| {
            on_proc(pid, |h| unsafe {
                SetPriorityClass(h, PROCESS_CREATION_FLAGS(c)).is_ok()
            })
        }),
        "cpu_affinity" => value.parse::<u64>().is_ok_and(|m| {
            on_proc(pid, |h| unsafe {
                SetProcessAffinityMask(h, m as usize).is_ok()
            })
        }),
        "io_priority" => label(&[("verylow", 0), ("low", 1), ("normal", 2), ("high", 3)])
            .is_some_and(|mut v| {
                on_proc(pid, |h| unsafe {
                    NtSetInformationProcess(h, IO_CLASS, &mut v as *mut u32 as *mut c_void, 4) == 0
                })
            }),
        "gpu_priority" => label(&[
            ("idle", 0),
            ("belownormal", 1),
            ("normal", 2),
            ("abovenormal", 3),
            ("high", 4),
            ("realtime", 5),
        ])
        .is_some_and(|v| {
            on_proc(pid, |h| unsafe {
                D3DKMTSetProcessSchedulingPriorityClass(h, v as i32) == 0
            })
        }),
        "mem_priority" => label(&[
            ("verylow", 1),
            ("low", 2),
            ("medium", 3),
            ("belownormal", 4),
            ("normal", 5),
        ])
        .is_some_and(|v| {
            on_proc(pid, |h| unsafe {
                update(
                    h,
                    ProcessMemoryPriority,
                    MEMORY_PRIORITY_INFORMATION {
                        MemoryPriority: MEMORY_PRIORITY(v),
                    },
                )
            })
        }),
        "boost" => on_proc(pid, |h| unsafe { SetProcessPriorityBoost(h, !on).is_ok() }),
        "efficiency_mode" => on_proc(pid, |h| unsafe {
            let class_ok =
                SetPriorityClass(h, PROCESS_CREATION_FLAGS(if on { 0x40 } else { 0x20 })).is_ok();
            let throttle_ok = update(
                h,
                ProcessPowerThrottling,
                throttling(EFFICIENCY_FLAG, if on { EFFICIENCY_FLAG } else { 0 }),
            );
            class_ok && throttle_ok
        }),
        "powerplan" => set_power_plan_native(value),
        _ => false,
    }
}

#[derive(Default)]
struct RuleEngine {
    sys: System,
    known_names: HashMap<u32, String>,
    applied_rules: HashMap<u32, HashMap<String, String>>,
    logged_failures: HashSet<(u32, String)>,
    applied_power_plans: Vec<(String, String)>,
    current_plan_id: Option<String>,
    default_plan: Option<String>,
    needs_reset: bool,
}

impl RuleEngine {
    fn tick(&mut self, app: &tauri::AppHandle) {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let procs = self.sys.processes();
        self.known_names
            .retain(|pid, _| procs.contains_key(&Pid::from_u32(*pid)));
        self.applied_rules
            .retain(|pid, _| procs.contains_key(&Pid::from_u32(*pid)));
        self.logged_failures
            .retain(|(pid, _)| procs.contains_key(&Pid::from_u32(*pid)));
        for (pid, p) in procs {
            self.known_names
                .entry(pid.as_u32())
                .or_insert_with(|| p.name().to_string_lossy().into_owned());
        }

        let Ok(store) = app.store("always.json") else {
            return;
        };
        if self.default_plan.is_none() {
            self.default_plan = get_power_plans()
                .into_iter()
                .find(|p| p.active)
                .map(|p| p.id);
        }

        let running: HashSet<&str> = self.known_names.values().map(String::as_str).collect();
        let mut plans = std::mem::take(&mut self.applied_power_plans);
        plans.retain(|(name, _)| running.contains(name.as_str()));
        for (_, id) in &plans {
            if self.current_plan_id.as_deref() != Some(id.as_str()) {
                set_power_plan_native(id);
                self.current_plan_id = Some(id.clone());
                self.needs_reset = true;
            }
        }
        self.applied_power_plans = plans;

        if self.needs_reset && self.applied_power_plans.is_empty() {
            if let Some(default) = &self.default_plan {
                if self.current_plan_id.as_deref() != Some(default.as_str()) {
                    set_power_plan_native(default);
                    self.current_plan_id = Some(default.clone());
                }
            }
            self.needs_reset = false;
        }

        let rules: Vec<(String, String, String)> = store
            .keys()
            .into_iter()
            .filter_map(|key| {
                let v = store.get(&key)?;
                let ty = v.get("type")?.as_str()?.to_owned();
                let val = match v.get("value")? {
                    n if n.is_number() => n.to_string(),
                    s => s.as_str()?.to_owned(),
                };
                Some((key, ty, val))
            })
            .collect();

        for (&pid, name) in &self.known_names {
            let prefix = format!("{name}_");
            for (key, ty, val) in rules.iter().filter(|r| r.0.starts_with(&prefix)) {
                let done = self.applied_rules.entry(pid).or_default();
                if done.get(key) == Some(val) {
                    continue;
                }
                if apply_rule_native(pid, ty, val) {
                    done.insert(key.clone(), val.clone());
                    self.logged_failures.remove(&(pid, key.clone()));
                    if ty == "powerplan" {
                        self.applied_power_plans.push((name.clone(), val.clone()));
                        self.current_plan_id = Some(val.clone());
                        self.needs_reset = true;
                    }
                } else if self.logged_failures.insert((pid, key.clone())) {
                    log::warn!("failed to apply rule {key}={val} to pid {pid}");
                }
            }
        }
    }
}

pub(crate) fn spawn_rule_engine(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut engine = RuleEngine::default();
        loop {
            engine.tick(&app);
            let ms = app
                .store("settings.json")
                .ok()
                .and_then(|s| s.get("polling"))
                .and_then(|v| v.as_u64());
            std::thread::sleep(Duration::from_millis(ms.unwrap_or(2000)));
        }
    });
}
