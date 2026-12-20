use rayon::prelude::*;
use serde::Serialize;
use std::{collections::HashMap, ffi::c_void, mem::size_of, sync::Mutex};
use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::State;
use windows::{
    core::BOOL,
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::Threading::{
            GetPriorityClass, GetProcessAffinityMask, GetProcessInformation,
            GetProcessPriorityBoost, OpenProcess, ProcessMemoryPriority, ProcessPowerThrottling,
            SetProcessInformation, TerminateProcess, MEMORY_PRIORITY_INFORMATION,
            PROCESS_ALL_ACCESS, PROCESS_INFORMATION_CLASS,
            PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_STATE,
        },
    },
};

use super::rules::apply_rule_native;

const IO_CLASS: u32 = 33;
pub(crate) const EFFICIENCY_FLAG: u32 = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(
        h: HANDLE,
        class: u32,
        info: *mut c_void,
        len: u32,
        ret: *mut u32,
    ) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTGetProcessSchedulingPriorityClass(h: HANDLE, class: *mut i32) -> i32;
}

fn with_process_handle<T>(pid: u32, f: impl FnOnce(HANDLE) -> T) -> Option<T> {
    let h = unsafe { OpenProcess(PROCESS_ALL_ACCESS, false, pid) }.ok()?;
    let result = f(h);
    let _ = unsafe { CloseHandle(h) };
    Some(result)
}

pub(crate) fn on_proc(pid: u32, f: impl FnOnce(HANDLE) -> bool) -> bool {
    with_process_handle(pid, f).unwrap_or(false)
}

unsafe fn query<T>(h: HANDLE, class: PROCESS_INFORMATION_CLASS, mut v: T) -> Option<T> {
    GetProcessInformation(
        h,
        class,
        &mut v as *mut T as *mut c_void,
        size_of::<T>() as u32,
    )
    .ok()
    .map(|_| v)
}

pub(crate) unsafe fn update<T>(h: HANDLE, class: PROCESS_INFORMATION_CLASS, mut v: T) -> bool {
    SetProcessInformation(
        h,
        class,
        &mut v as *mut T as *mut c_void,
        size_of::<T>() as u32,
    )
    .is_ok()
}

pub(crate) fn throttling(control: u32, state: u32) -> PROCESS_POWER_THROTTLING_STATE {
    PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: control,
        StateMask: state,
    }
}

#[tauri::command]
pub fn set_cpu_priority(pid: u32, priority: String) -> bool {
    apply_rule_native(pid, "cpu_priority", &priority)
}

#[tauri::command]
pub fn set_process_affinity(pid: u32, affinity: u64) -> bool {
    apply_rule_native(pid, "cpu_affinity", &affinity.to_string())
}

#[tauri::command]
pub fn set_io_priority(pid: u32, priority: String) -> bool {
    apply_rule_native(pid, "io_priority", &priority)
}

#[tauri::command]
pub fn set_gpu_priority(pid: u32, priority: String) -> bool {
    apply_rule_native(pid, "gpu_priority", &priority)
}

#[tauri::command]
pub fn set_memory_priority(pid: u32, priority: String) -> bool {
    apply_rule_native(pid, "mem_priority", &priority)
}

#[tauri::command]
pub fn set_process_boost(pid: u32, enable: bool) -> bool {
    apply_rule_native(pid, "boost", &enable.to_string())
}

#[tauri::command]
pub fn set_efficiency_mode(pid: u32, enable: bool) -> bool {
    apply_rule_native(pid, "efficiency_mode", &enable.to_string())
}

#[tauri::command]
pub fn terminate_process(pid: u32) -> bool {
    on_proc(pid, |h| unsafe { TerminateProcess(h, 1).is_ok() })
}

#[derive(Serialize, Default)]
pub struct ProcessInfo {
    pid: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exe_path: Option<String>,
    cpu: f32,
    priority: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    affinity: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    io_priority: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mem_priority: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    boost: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    efficiency_mode: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gpu_priority: Option<i32>,
}

pub struct AppState {
    pub(crate) sys: Mutex<System>,
    pub(crate) static_cache: Mutex<HashMap<u32, u64>>,
}

fn refresh_kind() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing()
        .with_cpu()
        .with_exe(UpdateKind::OnlyIfNotSet)
}

fn process_info(pid: u32, cpu: f32) -> ProcessInfo {
    let base = |priority| ProcessInfo {
        pid: pid as i32,
        cpu,
        priority,
        ..Default::default()
    };
    with_process_handle(pid, |h| unsafe {
        ProcessInfo {
            affinity: {
                let (mut proc_mask, mut sys_mask) = (0usize, 0usize);
                GetProcessAffinityMask(h, &mut proc_mask, &mut sys_mask)
                    .ok()
                    .map(|_| proc_mask as u64)
            },
            io_priority: {
                let (mut v, mut n) = (0u32, 0u32);
                (NtQueryInformationProcess(
                    h,
                    IO_CLASS,
                    &mut v as *mut u32 as *mut c_void,
                    4,
                    &mut n,
                ) == 0)
                    .then_some(v as i32)
            },
            mem_priority: query(
                h,
                ProcessMemoryPriority,
                MEMORY_PRIORITY_INFORMATION::default(),
            )
            .map(|i| i.MemoryPriority.0 as i32),
            boost: {
                let mut disabled = BOOL::default();
                GetProcessPriorityBoost(h, &mut disabled)
                    .ok()
                    .map(|_| !disabled.as_bool())
            },
            efficiency_mode: query(h, ProcessPowerThrottling, throttling(0, 0))
                .map(|s| s.ControlMask & s.StateMask & EFFICIENCY_FLAG != 0),
            gpu_priority: {
                let mut class = 2;
                (D3DKMTGetProcessSchedulingPriorityClass(h, &mut class) == 0).then_some(class)
            },
            ..base(match GetPriorityClass(h) {
                0x40 => 19,
                0x4000 => 10,
                0x8000 => -5,
                0x80 => -10,
                0x100 => -20,
                _ => 0,
            })
        }
    })
    .unwrap_or_else(|| base(-1))
}

fn named(mut info: ProcessInfo, p: &Process) -> ProcessInfo {
    info.name = Some(p.name().to_string_lossy().into_owned());
    info.exe_path = p.exe().map(|e| e.to_string_lossy().into_owned());
    info
}

#[tauri::command]
pub fn reset_process_cache(state: State<AppState>) {
    state.static_cache.lock().unwrap().clear();
}

#[tauri::command(async)]
pub fn get_process_list(state: State<AppState>) -> Vec<ProcessInfo> {
    let mut sys = state.sys.lock().unwrap();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind());
    let mut cache = state.static_cache.lock().unwrap();
    let procs = sys.processes();
    cache.retain(|pid, _| procs.contains_key(&Pid::from_u32(*pid)));

    let jobs: Vec<_> = procs
        .iter()
        .map(|(pid, p)| {
            let pid = pid.as_u32();
            (
                pid,
                p,
                cache.insert(pid, p.start_time()) != Some(p.start_time()),
            )
        })
        .collect();
    jobs.into_par_iter()
        .map(|(pid, p, fresh)| {
            let cpu_count = sys.cpus().len().max(1) as f32;
            let info = process_info(pid, p.cpu_usage() / cpu_count);
            if fresh {
                named(info, p)
            } else {
                info
            }
        })
        .collect()
}

#[tauri::command(async)]
pub fn get_process_by_pid(pid: i32, state: State<AppState>) -> Option<ProcessInfo> {
    let id = Pid::from_u32(pid as u32);
    let mut sys = state.sys.lock().unwrap();
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[id]), true, refresh_kind());
    let p = sys.process(id)?;
    let cpu_count = sys.cpus().len().max(1) as f32;
    Some(named(
        process_info(pid as u32, p.cpu_usage() / cpu_count),
        p,
    ))
}

#[derive(Serialize)]
pub struct SystemStats {
    cpu_usage: f32,
    ram_total: u64,
    ram_used: u64,
    ram_percentage: f32,
    uptime: u64,
    os_name: String,
}

#[tauri::command(async)]
pub fn get_system_stats(state: State<AppState>) -> SystemStats {
    let mut sys = state.sys.lock().unwrap();
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    let (ram_total, ram_used) = (sys.total_memory(), sys.used_memory());
    SystemStats {
        cpu_usage: sys.global_cpu_usage(),
        ram_total,
        ram_used,
        ram_percentage: if ram_total > 0 {
            ram_used as f32 / ram_total as f32 * 100.0
        } else {
            0.0
        },
        uptime: System::uptime(),
        os_name: System::long_os_version().unwrap_or_else(|| "Windows".into()),
    }
}
