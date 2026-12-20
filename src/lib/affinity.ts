import { invoke } from "@tauri-apps/api/core";

export const getCpuAffinity = (array: number[]) => {
    const modified = array.map((x: number) => (x = 2 ** x));
    return modified.reduce((total: number, num: number) => total + num, 0);
};

export const bitmaskToCpuArray = (mask: number | undefined): number[] | null => {
    if (mask === undefined || mask < 0) return null;

    const bits: number[] = [];
    let n = BigInt(mask);
    let index = 0;

    while (n > 0n) {
        if ((n & 1n) === 1n) {
            bits.push(index);
        }
        n >>= 1n;
        index++;
    }

    return bits;
};

export function formatAffinity(affinity: number[] | null): string {
    if (affinity === null) return "Protected";
    if (affinity.length === 0) return "All cores";

    const sorted = [...affinity].sort((a, b) => a - b);
    const ranges: string[] = [];
    let start = sorted[0];
    let end = sorted[0];

    for (let i = 1; i <= sorted.length; i++) {
        if (i < sorted.length && sorted[i] === end + 1) {
            end = sorted[i];
        } else {
            ranges.push(start === end ? `${start}` : `${start}-${end}`);
            start = end = sorted[i];
        }
    }

    return ranges.join(", ");
}

export const setProcessAffinity = async (pid: number, affinity: number | string) => {
    const mask = typeof affinity === "string" ? Number(affinity) : affinity;
    if (!Number.isFinite(mask)) return;
    await invoke("set_process_affinity", { pid, affinity: mask });
};

export function getCpuCoresArray(): number[] {
    const totalCores = navigator.hardwareConcurrency;
    return Array.from({ length: totalCores }, (_, index) => index);
}
