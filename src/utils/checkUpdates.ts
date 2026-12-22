import { check } from "@tauri-apps/plugin-updater";
import { ask } from "@tauri-apps/plugin-dialog";
import { relaunch } from "@tauri-apps/plugin-process";

export async function checkAndUpdate() {
    try {
        const update = await check();
        if (!update) return;

        let updateAsk = await ask("An update is available. Do you want to update?", {
            title: "Update Available",
            kind: "info",
            okLabel: "Update",
            cancelLabel: "Later",
        });

        if (updateAsk === true) {
            await update.downloadAndInstall();
            await relaunch();
        } else {
            return;
        }
    } catch (error) {
        console.error(error);
    }
}
