/** One open note: type or dictate; it saves itself. */
import React, {
  useCallback,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import {
  ArrowLeft,
  AudioLines,
  FileDown,
  Mic,
  MicVocal,
  Trash2,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, events, type NoteDictation } from "@/bindings";
import { useNoteDictationStore } from "@/stores/noteDictationStore";
import { formatDateTime } from "@/utils/dateFormat";
import { Button } from "../ui/Button";
import { IconButton } from "./IconButton";
import { closeDraft, errorText, ok } from "./noteBackend";
import { addTag, type NoteDraft } from "./noteDraft";

/** Start, stop, or wait: the dictation into this note. */
const DictateButton: React.FC<{ draft: NoteDraft }> = ({ draft }) => {
  const { t } = useTranslation();
  const { phase, noteId, start, stop } = useNoteDictationStore();
  const [saving, setSaving] = useState(false);
  const mine = noteId !== null && noteId === draft.note?.id;

  const dictate = async () => {
    // The dictation is added to the stored note, so store it first.
    setSaving(true);
    const id = await draft.store();
    setSaving(false);
    if (id !== null) await start(id);
  };

  if (mine && phase === "recording") {
    return (
      <Button
        variant="danger"
        size="sm"
        className="flex items-center gap-2"
        onClick={() => {
          // Text saved before the dictation arrives can't conflict with it.
          if (draft.status !== "conflict") void draft.flush();
          void stop();
        }}
      >
        <AudioLines
          className="h-4 w-4 motion-safe:animate-pulse"
          aria-hidden="true"
        />
        <span>{t("notes.stop")}</span>
      </Button>
    );
  }

  const label =
    mine && phase === "transcribing"
      ? t("notes.transcribing")
      : mine && phase === "starting"
        ? t("notes.starting")
        : t("notes.dictate");
  return (
    <Button
      variant="primary"
      size="sm"
      className="flex items-center gap-2"
      disabled={saving || phase !== "idle"}
      onClick={dictate}
    >
      <Mic className="h-4 w-4" aria-hidden="true" />
      <span>{label}</span>
    </Button>
  );
};

const Warning: React.FC<{ text: string; children?: React.ReactNode }> = ({
  text,
  children,
}) => (
  <div
    role="alert"
    className="flex flex-wrap items-center gap-2 rounded-lg border border-error px-3 py-2 text-sm"
  >
    <span className="min-w-44 flex-1">{text}</span>
    {children}
  </div>
);

const Dictations: React.FC<{ dictations: NoteDictation[] }> = ({
  dictations,
}) => {
  const { t, i18n } = useTranslation();
  return (
    <div className="max-h-32 shrink-0 divide-y divide-line overflow-y-auto rounded-lg border border-line text-sm">
      {dictations.length === 0 && (
        <p className="px-3 py-2 text-ink-3">{t("notes.noDictations")}</p>
      )}
      {dictations.map((dictation) => (
        <div key={dictation.id} className="px-3 py-2">
          <p className="text-xs text-ink-3">
            {t("notes.asTranscribed", {
              time: formatDateTime(
                String(Math.floor(dictation.created_at / 1000)),
                i18n.language,
              ),
            })}
          </p>
          <p className="cursor-text select-text whitespace-pre-wrap break-words">
            {dictation.raw_text}
          </p>
        </div>
      ))}
    </div>
  );
};

const Tags: React.FC<{ draft: NoteDraft }> = ({ draft }) => {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const { tags } = draft.fields;

  const add = () => {
    const next = addTag(tags, text);
    if (next !== tags) draft.edit({ tags: next });
    setText("");
  };

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {tags.map((tag) => (
        <span
          key={tag}
          className="flex items-center gap-1 rounded-md border border-line-strong px-2 text-xs text-ink-2"
        >
          {tag}
          <button
            type="button"
            aria-label={t("notes.removeTag", { tag })}
            onClick={() =>
              draft.edit({ tags: tags.filter((other) => other !== tag) })
            }
            className="cursor-pointer text-ink-3 hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <X className="h-3 w-3" aria-hidden="true" />
          </button>
        </span>
      ))}
      <input
        value={text}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.nativeEvent.isComposing) add();
        }}
        onBlur={add}
        placeholder={t("notes.tagPlaceholder")}
        aria-label={t("notes.addTag")}
        className="w-20 rounded-md border border-transparent bg-transparent px-2 text-xs placeholder:text-ink-3 hover:border-line-strong focus:border-logo-primary focus:outline-none"
      />
    </div>
  );
};

const SaveStatus: React.FC<{ draft: NoteDraft }> = ({ draft }) => {
  const { t, i18n } = useTranslation();
  if (draft.status === "saving") return <span>{t("notes.saving")}</span>;
  if (draft.status !== "saved") return <span>{t("notes.notSaved")}</span>;
  if (!draft.note) return null;
  const time = new Intl.DateTimeFormat(i18n.language, {
    hour: "2-digit",
    minute: "2-digit",
  }).format(draft.note.updated_at);
  return <span>{t("notes.saved", { time })}</span>;
};

export const NoteEditor: React.FC<{
  draft: NoteDraft;
  onClose: () => void;
}> = ({ draft, onClose }) => {
  const { t } = useTranslation();
  useSyncExternalStore(draft.subscribe, draft.getVersion);
  const phase = useNoteDictationStore((s) => s.phase);
  const dictatingInto = useNoteDictationStore((s) => s.noteId);
  const failedNoteId = useNoteDictationStore((s) => s.failedNoteId);
  const clearFailure = useNoteDictationStore((s) => s.clearFailure);
  const [dictations, setDictations] = useState<NoteDictation[]>([]);
  const [showDictations, setShowDictations] = useState(false);
  const bodyRef = useRef<HTMLTextAreaElement>(null);

  const noteId = draft.note?.id ?? null;
  const dictating = phase !== "idle" && dictatingInto === noteId;
  const empty = noteId === null && !draft.dirty;

  useEffect(() => {
    if (draft.note === null) bodyRef.current?.focus();
  }, [draft]);

  useEffect(() => {
    const saveNow = () => {
      if (draft.status !== "conflict") void draft.flush();
    };
    window.addEventListener("blur", saveNow);
    return () => {
      window.removeEventListener("blur", saveNow);
      void closeDraft(draft);
    };
  }, [draft]);

  const loadDictations = useCallback(async () => {
    if (noteId === null) return;
    try {
      setDictations(ok(await commands.getNoteDictations(noteId)));
    } catch (error) {
      console.error("Failed to load the note's dictations:", error);
    }
  }, [noteId]);

  useEffect(() => {
    void loadDictations();
    const unlisten = events.noteDictatedEvent.listen(({ payload }) => {
      draft.receive(payload.note);
      if (payload.note.id === noteId) void loadDictations();
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [draft, noteId, loadDictations]);

  const fail = (error: unknown) =>
    toast.error(t("notes.failed", { error: errorText(error) }));

  const close = async () => {
    if (await draft.flush()) onClose();
  };

  const exportNote = async () => {
    const id = await draft.store();
    if (id === null) return;
    try {
      if (ok(await commands.exportNote(id))) toast.success(t("notes.exported"));
    } catch (error) {
      fail(error);
    }
  };

  const trash = async () => {
    const id = await draft.store();
    if (id === null) return;
    try {
      ok(await commands.trashNote(id));
      toast.success(t("notes.movedToTrash"));
      onClose();
    } catch (error) {
      fail(error);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2">
      <div className="flex flex-wrap items-center gap-1.5">
        <IconButton label={t("notes.back")} onClick={close}>
          <ArrowLeft className="h-4 w-4" aria-hidden="true" />
        </IconButton>
        <DictateButton draft={draft} />
        <span className="flex-1" />
        <Button
          variant="secondary"
          size="sm"
          className="flex items-center gap-2"
          aria-expanded={showDictations}
          onClick={() => setShowDictations((shown) => !shown)}
        >
          <MicVocal className="h-4 w-4" aria-hidden="true" />
          <span>{t("notes.dictations")}</span>
          <span className="tabular-nums text-ink-3">{dictations.length}</span>
        </Button>
        <IconButton
          label={t("notes.export")}
          onClick={exportNote}
          disabled={empty}
        >
          <FileDown className="h-4 w-4" aria-hidden="true" />
        </IconButton>
        <IconButton
          label={t("notes.moveToTrash")}
          onClick={trash}
          disabled={empty || dictating}
        >
          <Trash2 className="h-4 w-4" aria-hidden="true" />
        </IconButton>
      </div>
      <input
        value={draft.fields.title}
        onChange={(event) => draft.edit({ title: event.target.value })}
        placeholder={t("notes.titlePlaceholder")}
        aria-label={t("notes.titlePlaceholder")}
        className="w-full rounded-md bg-transparent px-1 py-0.5 text-lg font-semibold focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      />
      <textarea
        ref={bodyRef}
        value={draft.fields.body}
        onChange={(event) => draft.edit({ body: event.target.value })}
        placeholder={t("notes.bodyPlaceholder")}
        aria-label={t("notes.bodyPlaceholder")}
        className="min-h-32 w-full flex-1 resize-none rounded-lg border border-line bg-background px-3 py-2.5 text-sm leading-relaxed focus:border-logo-primary focus:outline-none"
      />
      {draft.status === "failed" && (
        <Warning text={t("notes.saveFailed")}>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void draft.flush()}
          >
            {t("notes.tryAgain")}
          </Button>
        </Warning>
      )}
      {draft.status === "conflict" && (
        <Warning text={t("notes.conflict")}>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void draft.keepBoth()}
          >
            {t("notes.keepBoth")}
          </Button>
        </Warning>
      )}
      {noteId !== null && failedNoteId === noteId && (
        <Warning text={t("notes.dictationFailed")}>
          <IconButton label={t("notes.dismiss")} onClick={clearFailure}>
            <X className="h-4 w-4" aria-hidden="true" />
          </IconButton>
        </Warning>
      )}
      {showDictations && <Dictations dictations={dictations} />}
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-ink-3">
        <Tags draft={draft} />
        <SaveStatus draft={draft} />
      </div>
    </div>
  );
};
