use windows::{
    core::{Interface, Result as WinResult, BSTR, HRESULT},
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::{
            TaskScheduler::{
                IExecAction, ILogonTrigger, IRegisteredTask, ITaskFolder, TASK_ACTION_EXEC,
                TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TASK_RUNLEVEL_HIGHEST,
                TASK_TRIGGER_LOGON,
            },
            Variant::VARIANT,
        },
    },
};

use super::task::with_task_folder;

const AUTOSTART_TASK_NAME: &str = "WinProcessAutostart";

fn existing_task(folder: &ITaskFolder) -> WinResult<Option<IRegisteredTask>> {
    match unsafe { folder.GetTask(&BSTR::from(AUTOSTART_TASK_NAME)) } {
        Ok(task) => Ok(Some(task)),
        Err(e) if e.code() == HRESULT::from_win32(ERROR_FILE_NOT_FOUND.0) => Ok(None),
        Err(e) => Err(e),
    }
}

#[tauri::command(async)]
pub fn enable_autostart() -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .into_owned();
    with_task_folder(|service, folder| unsafe {
        let def = service.NewTask(0)?;
        let info = def.RegistrationInfo()?;
        info.SetAuthor(&BSTR::from("WinProcess"))?;
        info.SetDescription(&BSTR::from(
            "Launch WinProcess at logon with elevated privileges.",
        ))?;
        def.Principal()?.SetRunLevel(TASK_RUNLEVEL_HIGHEST)?;

        let settings = def.Settings()?;
        settings.SetStartWhenAvailable(true.into())?;
        settings.SetDisallowStartIfOnBatteries(false.into())?;
        settings.SetStopIfGoingOnBatteries(false.into())?;

        let trigger: ILogonTrigger = def.Triggers()?.Create(TASK_TRIGGER_LOGON)?.cast()?;
        trigger.SetUserId(&BSTR::from(
            std::env::var("USERNAME").unwrap_or_default().as_str(),
        ))?;
        trigger.SetEnabled(true.into())?;

        let action: IExecAction = def.Actions()?.Create(TASK_ACTION_EXEC)?.cast()?;
        action.SetPath(&BSTR::from(exe.as_str()))?;
        action.SetArguments(&BSTR::from("--tray"))?;

        let v = VARIANT::default();
        folder.RegisterTaskDefinition(
            &BSTR::from(AUTOSTART_TASK_NAME),
            &def,
            TASK_CREATE_OR_UPDATE.0,
            &v,
            &v,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &v,
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn disable_autostart() -> Result<(), String> {
    with_task_folder(|_, folder| unsafe {
        if existing_task(folder)?.is_some() {
            folder.DeleteTask(&BSTR::from(AUTOSTART_TASK_NAME), 0)?;
        }
        Ok(())
    })
}

#[tauri::command]
pub fn is_autostart_enabled() -> Result<bool, String> {
    with_task_folder(|_, folder| {
        existing_task(folder)?.map_or(Ok(false), |task| {
            unsafe { task.Enabled() }.map(|e| e.as_bool())
        })
    })
}
