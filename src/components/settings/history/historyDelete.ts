/**
 * Deleting one dictation, with an Undo. Its text and recording are deleted for
 * good when the time for the Undo is over, so nothing has to be kept aside;
 * until then the entry is only hidden.
 */
import { toast } from "sonner";
import { create } from "zustand";
import i18n from "@/i18n";
import { commands } from "@/bindings";
import { UNDO_MS, undoToast } from "@/lib/utils/undoToast";

/** The entries that are deleted, or about to be. Ids are never used again. */
export const useDeletedEntries = create<{ ids: ReadonlySet<number> }>(() => ({
  ids: new Set(),
}));

const waiting = new Map<number, { timer: number; message: string | number }>();

const show = (id: number) =>
  useDeletedEntries.setState(({ ids }) => ({
    ids: new Set([...ids].filter((other) => other !== id)),
  }));

const deleteNow = async (id: number) => {
  const entry = waiting.get(id);
  if (!entry) return;
  waiting.delete(id);
  clearTimeout(entry.timer);
  toast.dismiss(entry.message);
  try {
    const result = await commands.deleteHistoryEntry(id);
    if (result.status === "error") throw new Error(result.error);
  } catch (error) {
    console.error("Failed to delete entry:", error);
    show(id);
    toast.error(i18n.t("settings.history.deleteError"));
  }
};

export const deleteEntry = (id: number) => {
  if (waiting.has(id)) return;
  useDeletedEntries.setState(({ ids }) => ({ ids: new Set([...ids, id]) }));
  const message = undoToast(
    i18n.t("settings.history.deleted"),
    () => {
      const entry = waiting.get(id);
      if (!entry) return;
      waiting.delete(id);
      clearTimeout(entry.timer);
      show(id);
    },
    console.error,
  );
  const timer = window.setTimeout(() => void deleteNow(id), UNDO_MS);
  waiting.set(id, { timer, message });
};

/** Before the shown entries are counted, deleted or exported. */
export const deleteWaiting = () =>
  Promise.all([...waiting.keys()].map(deleteNow));
