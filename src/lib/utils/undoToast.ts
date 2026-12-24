/** A message that something was removed or moved, with an Undo in it. */
import { toast } from "sonner";
import { create } from "zustand";
import i18n from "@/i18n";

export const UNDO_MS = 8000;

/** Goes up when an Undo changed something, so what is shown is read again. */
export const useUndone = create<{ undone: number }>(() => ({ undone: 0 }));

/** Shows the message; `failed` is told when the Undo itself went wrong. */
export const undoToast = (
  message: string,
  undo: () => void | Promise<void>,
  failed: (error: unknown) => void,
) =>
  toast.success(message, {
    duration: UNDO_MS,
    action: {
      label: i18n.t("common.undo"),
      onClick: async () => {
        try {
          await undo();
        } catch (error) {
          failed(error);
        }
        useUndone.setState(({ undone }) => ({ undone: undone + 1 }));
      },
    },
  });
