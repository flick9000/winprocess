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

export const runPowerShell = async (command: string) => {
    const shell = Command.create("powershell", [...powershellArgs, command]);
    await shell.execute();
};
