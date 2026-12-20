mod commands;

use std::sync::Mutex;
use sysinfo::System;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
    RunEvent,
};
use tauri_plugin_store::StoreExt;
use windows::{
    core::{Result as WinResult, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE, LUID},
        Security::{
            AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES,
            SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

use commands::{
    autostart::{disable_autostart, enable_autostart, is_autostart_enabled},
    icon::get_process_icon,
    powerplan::{get_power_plans, set_power_plan},
    process::{
        get_process_by_pid, get_process_list, get_system_stats, reset_process_cache,
        set_cpu_priority, set_efficiency_mode, set_gpu_priority, set_io_priority,
        set_memory_priority, set_process_affinity, set_process_boost, terminate_process, AppState,
    },
    rules::spawn_rule_engine,
    startup::get_startup_entries,
    task::{get_scheduled_tasks, refresh_scheduled_tasks},
    window::{create_main_window, show_main},
};

fn enable_privilege(name: &str) -> WinResult<()> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )?;
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let mut luid = LUID::default();
        LookupPrivilegeValueW(PCWSTR::null(), PCWSTR(wide.as_ptr()), &mut luid)?;
        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None)?;
        CloseHandle(token)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app)
        }))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_os::init())
        .setup(|app| {
            for privilege in ["SeDebugPrivilege", "SeIncreaseBasePriorityPrivilege"] {
                if let Err(e) = enable_privilege(privilege) {
                    eprintln!("Failed to enable {privilege}: {e:?}");
                }
            }

            // first-time default settings
            let settings = app.store("settings.json")?;
            app.store("always.json")?;
            if settings.get("startup").is_none() {
                match enable_autostart() {
                    Ok(_) => settings.set("startup", true),
                    Err(err) => eprintln!("Failed to enable autostart: {err}"),
                }
            }
            if settings.get("polling").is_none() {
                settings.set("polling", 2000);
            }
            settings.save()?;

            spawn_rule_engine(app.handle().clone());

            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            if !std::env::args().any(|arg| arg == "--tray") {
                create_main_window(app)?;
            }

            let show = MenuItem::with_id(app, "show", "Show", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("WinProcess")
                .menu(&Menu::with_items(app, &[&show, &quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "quit" => app.exit(0),
                    "show" => show_main(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::DoubleClick { .. } = event {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .manage(AppState {
            sys: Mutex::new(System::new_all()),
            static_cache: Default::default(),
        })
        .invoke_handler(tauri::generate_handler![
            get_process_list,
            get_process_by_pid,
            get_process_icon,
            reset_process_cache,
            get_startup_entries,
            get_scheduled_tasks,
            refresh_scheduled_tasks,
            get_system_stats,
            get_power_plans,
            set_cpu_priority,
            set_process_affinity,
            set_io_priority,
            set_gpu_priority,
            set_memory_priority,
            set_process_boost,
            set_efficiency_mode,
            set_power_plan,
            terminate_process,
            enable_autostart,
            disable_autostart,
            is_autostart_enabled,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app, event| {
            if let RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit(); // keep running in the tray
            }
        });
}
