import { app } from "./app.svelte";

/** The largest file each place takes, in bytes. The same numbers as in share.rs. */
export const HOSTS = { filebin: null, tmpfiles: 100_000_000, uguu: 128 * 1024 * 1024 } as const;

/** How long tmpfiles.org can keep a file, in seconds. */
export const KEEP = [[600, "keep10m"], [3600, "keep1h"], [21_600, "keep6h"], [43_200, "keep12h"], [86_400, "keep1d"], [172_800, "keep2d"]] as const;

/** The filebin server in use, without the "https://". */
export const filebinName = () => app.settings.filebin_url.trim().replace(/^https?:\/\//, "").replace(/\/+$/, "") || "filebin.net";
