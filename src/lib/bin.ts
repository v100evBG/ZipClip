import { invoke } from "@tauri-apps/api/core";
import { recycle, refresh, toast } from "./app.svelte";
import { t } from "./i18n";

async function undo() {
  const failed = await invoke<number>("undo_recycle");
  await refresh(true);
  if (failed) toast(t("undoFailed", { n: failed }), { label: t("openBin"), run: () => invoke("open_recycle_bin") });
  else toast(t("restored"));
}

/** Moves files to the Recycle Bin and tells the user what happened. Returns how many were moved. */
export async function binWithToast(ids: number[]): Promise<number> {
  try {
    const gone = await recycle(ids);
    const left = ids.length - gone.length;
    if (!gone.length) toast(t("fileBusy"));
    else toast(left ? t("binnedSome", { n: gone.length, left }) : t("binned", { n: gone.length }), { label: t("undo"), run: undo });
    return gone.length;
  } catch {
    toast(t("fileBusy"));
    return 0;
  }
}
