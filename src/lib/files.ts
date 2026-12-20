import { Command } from "@tauri-apps/plugin-shell";
import { runPowerShell } from "./shell";

export const locatePath = async (path: string) => {
    await runPowerShell(`explorer.exe /select,${path}`);
};

export const runNewProcess = async (path: string) => {
    const args = ["/c", "start", "", path];
    const shell = Command.create("cmd", args);
    await shell.spawn();
};
