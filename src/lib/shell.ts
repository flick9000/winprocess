import { Command } from "@tauri-apps/plugin-shell";

export let powershellArgs = [
    "-NoProfile",
    "-NoLogo",
    "-NonInteractive",
    "-WindowStyle",
    "Hidden",
    "-ExecutionPolicy",
    "Bypass",
    "-Command",
];

export async function runPowerShell(command: string) {
    const result = await Command.create("powershell", [...powershellArgs, command]).execute();
    return result;
}

export async function spawnPowerShell(command: string) {
    const result = await Command.create("powershell", [...powershellArgs, command]).spawn();
    return result;
}

export async function runCommand(command: string, parameters: string[]) {
    const result = await Command.create(command, parameters).execute();
    return result;
}
