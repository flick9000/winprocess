import { Command } from "@tauri-apps/plugin-shell";
import { runCommand } from "./shell";

export async function locatePath(path: string) {
    await runCommand("explorer", [`/select,${path}`]);
}

export async function runNewProcess(path: string) {
    const args = ["/c", "start", "", path];
    const shell = Command.create("cmd", args);
    await shell.spawn();
}
