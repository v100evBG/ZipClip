import { invoke } from "@tauri-apps/api/core";
import { recycle, toast } from "./app.svelte";
import { t } from "./i18n";

/** Moves files to the Recycle Bin and tells the user what happened. Returns how many were moved. */
export async function binWithToast(ids: number[]): Promise<number> {
  try {
    const gone = await recycle(ids);
    const left = ids.length - gone.length;
    if (!gone.length) toast(t("fileBusy"));
    else toast(left ? t("binnedSome", { n: gone.length, left }) : t("binned", { n: gone.length }), { label: t("openBin"), run: () => invoke("open_recycle_bin") });
    return gone.length;
  } catch {
    toast(t("fileBusy"));
    return 0;
  }
}
