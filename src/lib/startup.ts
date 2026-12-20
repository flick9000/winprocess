import { runPowerShell } from "./shell";

function formatRegistryPath(registry: string) {
    return registry.replace(/^(HKCU|HKLM|HKCR|HKU|HKCC)(?!:)/i, "$1:");
}

export const regDel = async (path: string, item: string) => {
    await runPowerShell(
        `Remove-ItemProperty -Path "${formatRegistryPath(path)}" -Name "${item}" -Force`,
    );
};

export const toggleStartupEntry = async (
    name: string | null,
    source: string | null,
    registry: string | null,
    command: string | null,
    state: string | null,
) => {
    if (!name || !source || !command || !state) return;

    if (source == "User Folder") {
        const baseDir = command.split("\\Programs\\")[0];
        const parentPath = baseDir + "\\Programs\\Startup";
        let disabledFolder = `${parentPath}\\WinProcessDisabled`;

        async function createDisabledFolder() {
            await runPowerShell(
                `if (!(Test-Path "${disabledFolder}")) { (New-Item -ItemType Directory -Path "${disabledFolder}" -Force).Attributes = 'Hidden' }`,
            );
        }

        async function disableEntry() {
            await runPowerShell(
                `Move-Item -Path "${command}" -Destination "${disabledFolder}" -Force`,
            );
        }

        async function enableEntry() {
            await runPowerShell(`Move-Item -Path "${command}" -Destination "${parentPath}" -Force`);
        }

        if (state === "true") {
            await createDisabledFolder();
            await disableEntry();
        } else {
            await enableEntry();
        }
    }

    if (source == "Registry" && registry) {
        async function createDisabledKey(path: string) {
            const disabledKey = `${formatRegistryPath(path)}\\WinProcessDisabled`;
            await runPowerShell(
                `if (!(Test-Path "${disabledKey}")) { New-Item -Path "${disabledKey}" -Force } `,
            );
        }

        async function regAdd(path: string, item: string, command: string) {
            await runPowerShell(
                `New-ItemProperty -Path "${formatRegistryPath(path)}" -Name "${item}" -Value "${command}" -PropertyType "String" -Force`,
            );
        }

        if (state === "true") {
            await createDisabledKey(registry);
            await regDel(registry, name);
            await regAdd(`${registry}\\WinProcessDisabled`, name, command);
        }

        if (registry.includes("WinProcessDisabled") && state === "false") {
            const parentKey = formatRegistryPath(registry.replace("\\WinProcessDisabled", ""));
            await regDel(registry, name);
            await regAdd(parentKey, name, command);
        }

        if (registry.includes("AutorunsDisabled") && state === "false") {
            await regDel(formatRegistryPath(registry), name);
            await regAdd("HKCU:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", name, command);
        }
    }

    if (source == "Service" && registry) {
        const path = formatRegistryPath(registry);
        if (state === "true") {
            await runPowerShell(
                `Set-ItemProperty -Path "${path}" -Name "Start" -Value 4 -Type DWord`,
            );
        } else {
            await runPowerShell(
                `Set-ItemProperty -Path "${path}" -Name "Start" -Value 3 -Type DWord`,
            );
        }
    }
};
