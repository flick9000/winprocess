import { runPowerShell } from "./shell";

export const toggleScheduledTask = async (
    name: string | null,
    path: string | null,
    state: string | null,
) => {
    if (!name || !path || !state) return;
    const lastIndex = path.lastIndexOf("\\");
    const parentPath = path.slice(0, lastIndex + 1);

    if (state === "false") {
        await runPowerShell(`Enable-ScheduledTask -TaskPath "${parentPath}" -TaskName "${name}"`);
    } else {
        await runPowerShell(`Disable-ScheduledTask -TaskPath "${parentPath}" -TaskName "${name}"`);
    }
};

export const actionScheduledTask = async (
    name: string | null,
    path: string | null,
    state: string | null,
    status: string | null,
) => {
    if (!name || !path || !state) return;
    const lastIndex = path.lastIndexOf("\\");
    const parentPath = path.slice(0, lastIndex + 1);
    if (state === "true" && status === "Running") {
        await runPowerShell(`Stop-ScheduledTask -TaskPath "${parentPath}" -TaskName "${name}"`);
    } else {
        await runPowerShell(`Start-ScheduledTask -TaskPath "${parentPath}" -TaskName "${name}"`);
    }
};

export const deleteScheduledTask = async (name: string | null, path: string | null) => {
    if (!name || !path) return;
    const lastIndex = path.lastIndexOf("\\");
    const parentPath = path.slice(0, lastIndex + 1);
    await runPowerShell(
        `Unregister-ScheduledTask -TaskPath "${parentPath}" -TaskName "${name}" -Confirm:$false`,
    );
};
