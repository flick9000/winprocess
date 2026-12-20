import { invoke } from "@tauri-apps/api/core";
import { runPowerShell } from "./shell";

export const setCpuPriority = async (pid: number, priority: string) => {
    console.log(pid, priority);
    await invoke("set_cpu_priority", { pid, priority });
};

export const setIOPriority = async (pid: number, priority: string) => {
    await invoke("set_io_priority", { pid, priority });
};

export const setMemoryPriority = async (pid: number, priority: string) => {
    await invoke("set_memory_priority", { pid, priority });
};

export const setGPUPriority = async (pid: number, priority: string) => {
    await invoke("set_gpu_priority", { pid, priority });
};

export const setGPUPreference = async (path: string, priority: string) => {
    await runPowerShell(
        `New-ItemProperty -Path "HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences" -Name "${path}" -Value "${priority}" -PropertyType "String" -Force`,
    );
};

export const terminateProcess = async (pid: number) => {
    await invoke("terminate_process", { pid });
};

export const toggleProcessBoost = async (pid: number, toggle: string) => {
    await invoke("set_process_boost", { pid, enable: toggle === "true" });
};

export const toggleEfficiencyMode = async (pid: number, toggle: string) => {
    await invoke("set_efficiency_mode", { pid, enable: toggle === "true" });
};

export const locateProcess = async (pid: number) => {
    await runPowerShell(
        `$path = Get-Process -Id ${pid} | Select-Object -ExpandProperty Path; explorer.exe /select,$path`,
    );
};

export const restartProcess = async (pid: number, path: string) => {
    await runPowerShell(`Stop-Process -Id ${pid}; Start-Process -FilePath "${path}"`);
};

export const setPowerPlan = async (pid: number, id: string) => {
    await invoke("set_power_plan", { id });
};
