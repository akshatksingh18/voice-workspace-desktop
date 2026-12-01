import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { toast } from "sonner";
import i18n from "@/i18n";
import { commands, events } from "@/bindings";

type NoteDictationPhase = "idle" | "starting" | "recording" | "transcribing";

// The dictation into a note, followed even while the Notes page is closed. The
// text itself arrives in the note dictated event.
interface NoteDictationStore {
  phase: NoteDictationPhase;
  /** The note it goes into, while there is one. */
  noteId: number | null;
  /** The note whose last dictation could not be added. */
  failedNoteId: number | null;
  initialized: boolean;
  initialize: () => Promise<void>;
  start: (noteId: number) => Promise<void>;
  stop: () => Promise<void>;
  clearFailure: () => void;
}

// Nothing reports a start that never recorded (no model, for one), so waiting
// for it ends by itself.
const START_TIMEOUT_MS = 8000;

const IDLE = { phase: "idle", noteId: null } as const;

let startTimer: ReturnType<typeof setTimeout> | undefined;

export const useNoteDictationStore = create<NoteDictationStore>()(
  (set, get) => ({
    ...IDLE,
    failedNoteId: null,
    initialized: false,

    initialize: async () => {
      if (get().initialized) return;
      set({ initialized: true });

      await events.recordingStateEvent.listen(({ payload }) => {
        const { phase, noteId } = get();
        if (payload.phase === "started") {
          clearTimeout(startTimer);
          set(
            payload.note_id === null
              ? IDLE
              : { phase: "recording", noteId: payload.note_id },
          );
        } else if (payload.phase === "stopped" && phase === "recording") {
          set({ phase: "transcribing", noteId });
        } else if (payload.phase === "cancelled") {
          clearTimeout(startTimer);
          set(IDLE);
        }
      });

      await events.transcriptionCompleteEvent.listen(({ payload }) => {
        const { phase, noteId } = get();
        // Pasting ends on its own thread, so an earlier dictation's end can
        // arrive here.
        if (phase !== "transcribing" || payload.outcome === "typed") return;
        set({
          ...IDLE,
          failedNoteId: payload.outcome === "failed" ? noteId : null,
        });
        if (payload.outcome === "empty" || payload.outcome === "silent") {
          toast.info(i18n.t("notes.dictationEmpty"));
        }
      });

      // App says what went wrong.
      await listen("recording-error", () => {
        if (get().phase === "starting") set(IDLE);
      });
    },

    start: async (noteId) => {
      if (get().phase !== "idle") return;
      set({ phase: "starting", noteId, failedNoteId: null });
      clearTimeout(startTimer);
      startTimer = setTimeout(() => {
        if (get().phase === "starting") set(IDLE);
      }, START_TIMEOUT_MS);
      const result = await commands.startNoteDictation(noteId);
      if (result.status === "error" && get().phase === "starting") {
        clearTimeout(startTimer);
        set(IDLE);
        toast.error(i18n.t("notes.failed", { error: result.error }));
      }
    },

    stop: async () => {
      const result = await commands.stopNoteDictation();
      if (result.status === "error") {
        toast.error(i18n.t("notes.failed", { error: result.error }));
      }
    },

    clearFailure: () => set({ failedNoteId: null }),
  }),
);
