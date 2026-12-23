use serde::Serialize;
use std::collections::HashMap;
use winreg::{enums::*, types::FromRegValue, RegKey, HKEY};

#[derive(Serialize)]
pub struct StartupEntry {
    name: String,
    command: String,
    source: String,
    enabled: bool,
    registry_path: Option<String>,
}

fn read_services() -> Vec<StartupEntry> {
    const P: &str = r"SYSTEM\CurrentControlSet\Services";
    let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(P) else {
        return vec![];
    };
    root.enum_keys()
        .flatten()
        .filter_map(|name| {
            let k = root.open_subkey(&name).ok()?;
            let (start, ty): (u32, u32) = (k.get_value("Start").ok()?, k.get_value("Type").ok()?);
            let command: String = k.get_value("ImagePath").ok()?;
            let l = command.to_ascii_lowercase();
            if !(2..=4).contains(&start)
                || ty & 0x30 == 0
                || l.contains(r"\windows\")
                || l.contains("systemroot")
                || l.starts_with("system32")
            {
                return None;
            }
            Some(StartupEntry {
                registry_path: Some(format!(r"HKLM\{P}\{name}")),
                name,
                command,
                source: "Service".into(),
                enabled: start != 4,
            })
        })
        .collect()
}

fn read_run_key(hive: HKEY, path: &str, enabled: bool) -> Vec<StartupEntry> {
    let Ok(key) = RegKey::predef(hive).open_subkey(path) else {
        return vec![];
    };
    let registry_path = format!(
        r"{}\{path}",
        if hive == HKEY_CURRENT_USER {
            "HKCU"
        } else {
            "HKLM"
        }
    );
    key.enum_values()
        .flatten()
        .filter_map(|(name, v)| {
            if !matches!(v.vtype, RegType::REG_SZ | RegType::REG_EXPAND_SZ) {
                return None;
            }
            let command = String::from_reg_value(&v).ok().filter(|c| !c.is_empty())?;
            Some(StartupEntry {
                name,
                command,
                source: "Registry".into(),
                enabled,
                registry_path: Some(registry_path.clone()),
            })
        })
        .collect()
}

fn read_startup_folder(path: &str, source: &str) -> Vec<StartupEntry> {
    let (mut out, mut dirs) = (vec![], vec![std::path::PathBuf::from(path)]);
    while let Some(dir) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) {
                let command = p.to_string_lossy().into_owned();
                out.push(StartupEntry {
                    name: e.file_name().to_string_lossy().into_owned(),
                    enabled: !(command.contains("AutorunsDisabled")
                        || command.contains("WinProcessDisabled")),
                    command,
                    source: source.into(),
                    registry_path: None,
                });
            }
        }
    }
    out
}

#[tauri::command(async)]
pub fn get_startup_entries() -> Vec<StartupEntry> {
    const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    const ONCE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce";
    const WOW: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    let (lm, cu) = (HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER);

    let mut entries: Vec<StartupEntry> = [(cu, RUN), (lm, RUN), (cu, ONCE), (lm, ONCE), (lm, WOW)]
        .into_iter()
        .flat_map(|(h, p)| read_run_key(h, p, true))
        .collect();
    for base in [RUN, ONCE, WOW] {
        for suffix in ["WinProcessDisabled", "AutorunsDisabled"] {
            for hive in [lm, cu].into_iter().filter(|&h| base != WOW || h == lm) {
                entries.extend(read_run_key(hive, &format!(r"{base}\{suffix}"), false));
            }
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let user = format!(r"{appdata}\Microsoft\Windows\Start Menu\Programs\Startup");
        entries.extend(read_startup_folder(&user, "User Folder"));
    }
    entries.extend(read_startup_folder(
        r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Startup",
        "Startup Folder",
    ));
    entries.extend(read_services());

    let states: HashMap<String, bool> = RegKey::predef(cu)
        .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run")
        .map(|k| {
            k.enum_values()
                .flatten()
                .map(|(name, v)| (name, v.bytes.first() == Some(&2)))
                .collect()
        })
        .unwrap_or_default();
    for e in entries
        .iter_mut()
        .filter(|e| e.source == "Registry" && e.enabled)
    {
        if let Some(&state) = states.get(&e.name) {
            e.enabled = state;
        }
    }
    entries
}
