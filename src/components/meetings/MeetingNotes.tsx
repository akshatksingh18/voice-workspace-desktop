/** The user's own notes in a meeting: one note, also on the Notes page. */
import React, {
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type MutableRefObject,
} from "react";
import { Clock } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { Meeting } from "@/bindings";
import { closeDraft, openMeetingDraft } from "../notes/noteBackend";
import { IconButton } from "../notes/IconButton";
import type { NoteDraft } from "../notes/noteDraft";
import { timestamp } from "./meetingTranscript";

const NotesBox: React.FC<{
  draft: NoteDraft;
  title: string;
  /** When a meeting still running started: its time can be added. */
  runningSince?: number;
}> = ({ draft, title, runningSince }) => {
  const { t } = useTranslation();
  useSyncExternalStore(draft.subscribe, draft.getVersion);
  const { status } = draft;
  const shownTitle = useRef(title);
  const box = useRef<HTMLTextAreaElement>(null);

  /** A new line that starts with the meeting's time, ready to type on. */
  const addTime = (since: number) => {
    const before = draft.fields.body.trimEnd();
    const time = timestamp(Math.max(0, Date.now() - since));
    draft.edit({ body: `${before}${before ? "\n" : ""}${time} ` });
    requestAnimationFrame(() => {
      const field = box.current;
      if (!field) return;
      field.focus();
      field.setSelectionRange(field.value.length, field.value.length);
      field.scrollTop = field.scrollHeight;
    });
  };

  useEffect(() => {
    draft.retitle(shownTitle.current, title);
    shownTitle.current = title;
  }, [draft, title]);

  // Neither text is lost, and there is no question to answer in a meeting.
  useEffect(() => {
    if (status === "conflict") void draft.keepBoth();
  }, [draft, status]);

  useEffect(() => {
    const save = () => void draft.flush();
    window.addEventListener("blur", save);
    return () => window.removeEventListener("blur", save);
  }, [draft]);

  return (
    <div className="shrink-0">
      <div className="flex items-start gap-1.5">
        <textarea
          ref={box}
          value={draft.fields.body}
          onChange={(event) => draft.edit({ body: event.target.value })}
          placeholder={t("meetings.notesPlaceholder")}
          aria-label={t("meetings.notes")}
          className="block h-20 max-h-60 min-h-12 w-full resize-y rounded-lg border border-line-strong bg-background px-3 py-2 text-sm leading-relaxed focus:border-logo-primary focus:outline-none"
        />
        {runningSince !== undefined && (
          <IconButton
            label={t("meetings.addTime")}
            onClick={() => addTime(runningSince)}
          >
            <Clock className="h-4 w-4" aria-hidden="true" />
          </IconButton>
        )}
      </div>
      {status === "failed" && (
        <p role="alert" className="mt-1 text-xs text-error">
          {t("notes.saveFailed")}{" "}
          <button
            type="button"
            onClick={() => void draft.flush()}
            className="cursor-pointer underline"
          >
            {t("notes.tryAgain")}
          </button>
        </p>
      )}
    </div>
  );
};

export const MeetingNotes: React.FC<{
  meeting: Meeting;
  /** For saving the notes before they are exported. */
  draftRef?: MutableRefObject<NoteDraft | null>;
  running?: boolean;
}> = ({ meeting, draftRef, running = false }) => {
  const { t } = useTranslation();
  const [draft, setDraft] = useState<NoteDraft | null>(null);
  const [failed, setFailed] = useState(false);
  const { id, title } = meeting;
  const openTitle = useRef(title);
  openTitle.current = title;

  useEffect(() => {
    let live = true;
    let opened: NoteDraft | null = null;
    openMeetingDraft(id, openTitle.current)
      .then((found) => {
        if (!live) return;
        opened = found;
        if (draftRef) draftRef.current = found;
        setDraft(found);
      })
      .catch((error) => {
        console.error("Failed to load the meeting's notes:", error);
        if (live) setFailed(true);
      });
    return () => {
      live = false;
      if (draftRef) draftRef.current = null;
      if (opened) closeDraft(opened);
    };
  }, [id, draftRef]);

  if (failed) {
    return (
      <p className="shrink-0 text-xs text-error">{t("notes.loadFailed")}</p>
    );
  }
  return (
    draft && (
      <NotesBox
        draft={draft}
        title={title}
        runningSince={running ? meeting.started_at : undefined}
      />
    )
  );
};
