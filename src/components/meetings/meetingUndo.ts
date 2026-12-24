/** Deleting and moving meetings, each with an Undo in its message. */
import { toast } from "sonner";
import { create } from "zustand";
import i18n from "@/i18n";
import { commands } from "@/bindings";
import { errorText, ok } from "../notes/noteBackend";

/** Goes up when an Undo changed meetings, so what is shown is read again. */
export const useMeetingUndo = create<{ undone: number }>(() => ({ undone: 0 }));

const UNDO_MS = 8000;

export const failed = (error: unknown) =>
  toast.error(i18n.t("meetings.failed", { error: errorText(error) }));

const withUndo = (message: string, undo: () => Promise<void>) => {
  toast.success(message, {
    duration: UNDO_MS,
    action: {
      label: i18n.t("meetings.undo"),
      onClick: async () => {
        try {
          await undo();
        } catch (error) {
          failed(error);
        }
        useMeetingUndo.setState(({ undone }) => ({ undone: undone + 1 }));
      },
    },
  });
};

/** Moves meetings to the trash; false when that failed. */
export const trashMeetings = async (ids: number[]) => {
  try {
    ok(await commands.trashMeetings(ids));
  } catch (error) {
    failed(error);
    return false;
  }
  withUndo(i18n.t("meetings.trash.moved", { count: ids.length }), async () => {
    ok(await commands.restoreMeetings(ids));
  });
  return true;
};

/** Files meetings into `folder`, or out of any. Undo puts each back where it
 * was. */
export const moveMeetings = async (
  meetings: { id: number; folder: number | null }[],
  folder: { id: number; name: string } | null,
) => {
  ok(
    await commands.fileMeetings(
      meetings.map(({ id }) => id),
      folder?.id ?? null,
    ),
  );
  const before = new Map<number | null, number[]>();
  for (const meeting of meetings) {
    before.set(meeting.folder, [
      ...(before.get(meeting.folder) ?? []),
      meeting.id,
    ]);
  }
  const count = meetings.length;
  withUndo(
    folder
      ? i18n.t("meetings.folders.movedInto", { count, name: folder.name })
      : i18n.t("meetings.folders.movedOut", { count }),
    async () => {
      for (const [old, ids] of before) {
        ok(await commands.fileMeetings(ids, old));
      }
    },
  );
};
