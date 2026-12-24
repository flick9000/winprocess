import { runPowerShell, spawnPowerShell } from "./shell";

function formatRegistryPath(registry: string) {
    return registry.replace(/^(HKCU|HKLM|HKCR|HKU|HKCC)(?!:)/i, "$1:");
}

export async function regDel(path: string, item: string) {
    await runPowerShell(
        `Remove-ItemProperty -Path "${formatRegistryPath(path)}" -Name "${item}" -Force`,
    );
}

export async function toggleStartupEntry(
    name: string,
    source: string,
    registry: string | null,
    command: string,
    state: string,
) {
    if (source == "User Folder" || source === "Startup Folder") {
        const baseDir = command.split("\\Programs\\")[0];
        const parentPath = baseDir + "\\Programs\\Startup";
        const disabledFolder = `${parentPath}\\WinProcessDisabled`;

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

        await createDisabledFolder();
        state === "true" ? disableEntry() : enableEntry();
    }

    if (source == "Registry" && registry) {
        async function createDisabledKey(registry: string) {
            const disabledKey = `${formatRegistryPath(registry)}\\WinProcessDisabled`;
            await runPowerShell(
                `if (!(Test-Path "${disabledKey}")) { New-Item -Path "${disabledKey}" -Force }`,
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
            await regDel(registry, name);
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
}

export async function locateRegistry(registry: string) {
    await runPowerShell(
        `reg add HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Applets\\Regedit /v LastKey /t REG_SZ /d "${registry}" /f; regedit.exe`,
    );
}

export async function openProperties(path: string) {
    const lastSlashIndex = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));

    if (lastSlashIndex === -1) {
        console.error("Could not split path:", path);
        return;
    }

    const parent = path.substring(0, lastSlashIndex);
    const children = path.substring(lastSlashIndex + 1);

    await spawnPowerShell(
        `$shell = New-Object -COMObject Shell.Application; $shell.NameSpace('${parent}').ParseName('${children}').InvokeVerb('Properties'); Start-Sleep -Seconds 600`,
    );
}
