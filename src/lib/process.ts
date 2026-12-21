import { invoke } from "@tauri-apps/api/core";
import { runCommand, runPowerShell } from "./shell";

export async function setCpuPriority(pid: number, priority: string) {
    console.log(pid, priority);
    await invoke("set_cpu_priority", { pid, priority });
}

export async function setIOPriority(pid: number, priority: string) {
    await invoke("set_io_priority", { pid, priority });
}

export async function setMemoryPriority(pid: number, priority: string) {
    await invoke("set_memory_priority", { pid, priority });
}

export async function setGPUPriority(pid: number, priority: string) {
    await invoke("set_gpu_priority", { pid, priority });
}

export async function setGPUPreference(path: string, priority: string) {
    await runPowerShell(
        `New-ItemProperty -Path "HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences" -Name "${path}" -Value "${priority}" -PropertyType "String" -Force`,
    );
}

export async function terminateProcess(pid: number) {
    await invoke("terminate_process", { pid });
}

export async function toggleProcessBoost(pid: number, toggle: string) {
    await invoke("set_process_boost", { pid, enable: toggle === "true" });
}

export async function toggleEfficiencyMode(pid: number, toggle: string) {
    await invoke("set_efficiency_mode", { pid, enable: toggle === "true" });
}

export async function locateProcess(path: string) {
    await runCommand("explorer", [`/select,${path}`]);
}

export async function restartProcess(pid: number, path: string) {
    await runPowerShell(`Stop-Process -Id ${pid}; Start-Process -FilePath "${path}"`);
}

export async function setPowerPlan(pid: number, id: string) {
    await invoke("set_power_plan", { id });
}
