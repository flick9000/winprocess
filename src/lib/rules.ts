import { formatAffinity } from "./affinity";

export const getProcessRulesShortcut = async (process: { name: string }, always: any) => {
    let rules = [];
    const allRules = await always.keys();
    const itemRules = allRules.filter((rule: string) => rule.startsWith(`${process.name}_`));
    const entries = await Promise.all(
        itemRules.map(async (rule: string) => {
            const stored = await always.get(rule);
            if (!stored) return null;

            if (stored.type === "boost" || stored.type === "efficiency_mode") {
                if (stored.value === "true") {
                    stored.value = "";
                    stored.type = stored.type.toUpperCase();
                } else {
                    stored.value = "";
                    stored.type = stored.type.toLowerCase();
                }

                return stored.type.charAt(0);
            }

            if (stored.type === "cpu_affinity") {
                return formatAffinity(stored.cores);
            }

            const typeFirstLetter = stored.type.charAt(0);
            const valueFirstLetter = stored.value.charAt(0);
            const shortcut = typeFirstLetter + valueFirstLetter.toUpperCase();

            return shortcut;
        }),
    );
    rules = entries.filter(
        (entry): entry is { key: string; type: string; value: string } => entry !== null,
    );
    return rules;
};
