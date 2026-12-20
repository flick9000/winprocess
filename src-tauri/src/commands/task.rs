use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    sync::{mpsc, LazyLock, Mutex, OnceLock, RwLock},
    time::Duration,
};
use windows::{
    core::{Result as WinResult, BSTR},
    Win32::{
        Foundation::RPC_E_CHANGED_MODE,
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
            },
            TaskScheduler::{IRegisteredTask, ITaskFolder, ITaskService, TaskScheduler},
            Variant::VARIANT,
        },
    },
};

struct ComGuard;
impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn with_com<T>(f: impl FnOnce() -> WinResult<T>) -> Result<T, String> {
    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if init.is_err() && init != RPC_E_CHANGED_MODE {
        return Err(format!("CoInitializeEx failed: {init:?}"));
    }
    let _guard = init.is_ok().then_some(ComGuard);
    f().map_err(|e| format!("{e:?}"))
}

fn task_service() -> WinResult<ITaskService> {
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let v = VARIANT::default();
        service.Connect(&v, &v, &v, &v)?;
        Ok(service)
    }
}

pub(crate) fn with_task_folder<T>(
    f: impl FnOnce(&ITaskService, &ITaskFolder) -> WinResult<T>,
) -> Result<T, String> {
    with_com(|| unsafe {
        let service = task_service()?;
        let folder = service.GetFolder(&BSTR::from("\\"))?;
        f(&service, &folder)
    })
}

#[derive(Clone, Serialize)]
pub struct ScheduledTaskInfo {
    name: String,
    path: String,
    state: String,
    enabled: bool,
    author: String,
    last_run_time: Option<String>,
}

pub type Tasks = Result<Vec<ScheduledTaskInfo>, String>;

fn ole_date_to_iso(ole: f64) -> Option<String> {
    if ole == 0.0 {
        return None;
    }
    let epoch = chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?.and_hms_opt(0, 0, 0)?;
    let ms = ole.trunc() as i64 * 86_400_000 + (ole.fract().abs() * 86_400_000.0).round() as i64;
    Some(
        (epoch + chrono::Duration::milliseconds(ms))
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string(),
    )
}

fn extract_xml_field(xml: &str, tag: &str) -> Option<String> {
    Some(
        xml.split_once(&format!("<{tag}>"))?
            .1
            .split_once(&format!("</{tag}>"))?
            .0
            .trim()
            .into(),
    )
}

static AUTHORS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

fn author_of(task: &IRegisteredTask, path: &str) -> String {
    if let Some(a) = AUTHORS.lock().unwrap().get(path) {
        return a.clone();
    }
    let author = unsafe { task.Xml() }
        .ok()
        .and_then(|xml| extract_xml_field(&xml.to_string(), "Author"))
        .unwrap_or_default();
    AUTHORS.lock().unwrap().insert(path.into(), author.clone());
    author
}

fn child_path(parent: &str, name: &str) -> String {
    format!("{}\\{name}", if parent == "\\" { "" } else { parent })
}

unsafe fn collect_tasks(
    folder: &ITaskFolder,
    parent: &str,
    out: &mut Vec<ScheduledTaskInfo>,
) -> WinResult<()> {
    let tasks = folder.GetTasks(0)?;
    for i in 1..=tasks.Count()? {
        let task = tasks.get_Item(&VARIANT::from(i))?;
        let name = task.Name()?.to_string();
        let path = child_path(parent, &name);
        out.push(ScheduledTaskInfo {
            state: format!("{:?}", task.State()?),
            enabled: task.Enabled()?.as_bool(),
            last_run_time: task.LastRunTime().ok().and_then(ole_date_to_iso),
            author: author_of(&task, &path),
            name,
            path,
        });
    }
    let subfolders = folder.GetFolders(0)?;
    for i in 1..=subfolders.Count()? {
        let sub: ITaskFolder = subfolders.get_Item(&VARIANT::from(i))?;
        collect_tasks(&sub, &child_path(parent, &sub.Name()?.to_string()), out)?;
    }
    Ok(())
}

fn list_tasks(service: &ITaskService) -> WinResult<Vec<ScheduledTaskInfo>> {
    let mut out = Vec::with_capacity(64);
    unsafe { collect_tasks(&service.GetFolder(&BSTR::from("\\"))?, "\\", &mut out)? };
    let live: HashSet<&str> = out.iter().map(|t| t.path.as_str()).collect();
    AUTHORS
        .lock()
        .unwrap()
        .retain(|path, _| live.contains(path.as_str()));
    Ok(out)
}

static TASKS: RwLock<Vec<ScheduledTaskInfo>> = RwLock::new(Vec::new());
static WORKER: OnceLock<mpsc::Sender<(bool, mpsc::Sender<Tasks>)>> = OnceLock::new();

fn refresh_tasks(service: &ITaskService) -> WinResult<()> {
    *TASKS.write().unwrap() = list_tasks(service)?;
    Ok(())
}

fn worker() -> &'static mpsc::Sender<(bool, mpsc::Sender<Tasks>)> {
    WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(bool, mpsc::Sender<Tasks>)>();
        std::thread::spawn(move || {
            if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
                return;
            }
            let _guard = ComGuard;
            let Ok(service) = task_service() else { return };
            let _ = refresh_tasks(&service);
            loop {
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok((true, reply)) => {
                        let result = refresh_tasks(&service).map(|_| TASKS.read().unwrap().clone());
                        let _ = reply.send(result.map_err(|e| e.to_string()));
                    }
                    Ok((false, reply)) => drop(reply.send(Ok(TASKS.read().unwrap().clone()))),
                    Err(mpsc::RecvTimeoutError::Timeout) => drop(refresh_tasks(&service)),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });
        tx
    })
}

async fn query_tasks(force: bool) -> Tasks {
    let (tx, rx) = mpsc::channel();
    worker().send((force, tx)).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || rx.recv().map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())??
}

#[tauri::command(async)]
pub async fn get_scheduled_tasks() -> Tasks {
    query_tasks(false).await
}

#[tauri::command(async)]
pub async fn refresh_scheduled_tasks() -> Tasks {
    query_tasks(true).await
}
