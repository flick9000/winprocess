import { Command } from "@tauri-apps/plugin-shell";
import { runPowerShell } from "./shell";

export async function locatePath(path: string) {
    await runPowerShell(`explorer.exe /select,${path}`);
}

export async function runNewProcess(path: string) {
    const args = ["/c", "start", "", path];
    const shell = Command.create("cmd", args);
    await shell.spawn();
}
