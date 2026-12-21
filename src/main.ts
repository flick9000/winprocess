import { getCurrentWindow } from "@tauri-apps/api/window";
import { checkAndUpdate } from "./utils/checkAndUpdate";

checkAndUpdate();

document.addEventListener("contextmenu", (event) => {
    event.preventDefault();
});

document.addEventListener("DOMContentLoaded", async () => {
    const win = getCurrentWindow();
    await win.show();
    await win.setFocus();
});
