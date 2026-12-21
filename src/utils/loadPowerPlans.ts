import { Command } from "@tauri-apps/plugin-shell";

interface PowerPlan {
    id: string;
    name: string;
    active: boolean;
}

export async function getPowerPlans() {
    const shell = await Command.create("powercfg", "/list").execute();
    const output = shell.stdout;

    const regex =
        /([a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12})\s+\(([^)]+)\)(\s+\*)?/gi;

    const schemes: PowerPlan[] = [...output.matchAll(regex)].map((match) => ({
        id: match[1],
        name: match[2],
        active: Boolean(match[3]),
    }));

    return schemes;
}

export async function loadPowerPlans(container: Element | null) {
    try {
        if (!container) return;
        const plans = await getPowerPlans();
        const dropdown = container?.querySelector("ul");
        if (!dropdown) return;
        dropdown?.classList.add("always");

        dropdown.innerHTML = plans
            .map(
                (plan) =>
                    `<li class="menu-item">
                        <button class="nested-button" data-type="powerplan" data-value="${plan.id}">${plan.name}</button>
                        <div class="checked">
                            <img width="16" src="/check.svg" alt="" />
                        </div>
                    </li>`,
            )
            .join("");
    } catch (error) {
        console.error(error);
    }
}
