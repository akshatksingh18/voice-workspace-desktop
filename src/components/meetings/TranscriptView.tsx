/**
 * A meeting's blocks and gaps in time order. Click a block to select it for
 * Copy; click a speaker's name to rename that speaker in this meeting; the
 * pencil corrects a finished meeting's block.
 */
import React, { useLayoutEffect, useRef, useState } from "react";
import { Pencil } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type Block, type Gap } from "@/bindings";
import { IconButton } from "../notes/IconButton";
import { errorText, ok } from "../notes/noteBackend";
import { Button } from "../ui/Button";
import { speakerName, timestamp } from "./meetingTranscript";

export type Names = Partial<Record<string, string>>;

type Row =
  | { kind: "block"; at: number; block: Block }
  | { kind: "gap"; at: number; gap: Gap };

const SpeakerName: React.FC<{
  meetingId: number;
  speakerKey: string;
  names: Names;
  onNames: (names: Names) => void;
}> = ({ meetingId, speakerKey, names, onNames }) => {
  const { t } = useTranslation();
  const [editing, setEditing] = useState<string | null>(null);
  const shown = speakerName(speakerKey, names);

  const save = async () => {
    if (editing === null) return;
    const name = editing.trim();
    setEditing(null);
    if (name === (names[speakerKey] ?? "")) return;
    try {
      ok(await commands.nameMeetingSpeaker(meetingId, speakerKey, name));
      const next = { ...names };
      if (name) next[speakerKey] = name;
      else delete next[speakerKey];
      onNames(next);
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  if (editing !== null) {
    return (
      <input
        autoFocus
        value={editing}
        maxLength={60}
        placeholder={shown}
        aria-label={t("meetings.renameSpeaker", { name: shown })}
        onClick={(event) => event.stopPropagation()}
        onChange={(event) => setEditing(event.target.value)}
        onBlur={save}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
          if (event.key === "Escape") setEditing(null);
        }}
        className="w-40 rounded-md border border-logo-primary bg-background px-1.5 text-sm font-semibold focus:outline-none"
      />
    );
  }
  return (
    <button
      type="button"
      title={t("meetings.renameHint")}
      onClick={(event) => {
        event.stopPropagation();
        setEditing(names[speakerKey] ?? "");
      }}
      className={`cursor-pointer rounded-md text-sm font-semibold hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
        speakerKey === "you" ? "text-text" : "text-plum"
      }`}
    >
      {shown}
    </button>
  );
};

/** A block's words being corrected: Enter saves, Escape leaves them. */
const CorrectionField: React.FC<{
  block: Block;
  onSave: (text: string) => Promise<void>;
  onClose: () => void;
}> = ({ block, onSave, onClose }) => {
  const { t } = useTranslation();
  const [text, setText] = useState(block.text);
  const [saving, setSaving] = useState(false);

  const save = async () => {
    if (saving) return;
    const words = text.trim();
    if (!words || words === block.text) return onClose();
    setSaving(true);
    try {
      await onSave(words);
      onClose();
    } catch (error) {
      setSaving(false);
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  return (
    <div onClick={(event) => event.stopPropagation()}>
      <textarea
        autoFocus
        value={text}
        readOnly={saving}
        rows={Math.min(8, Math.max(2, Math.ceil(text.length / 80)))}
        aria-label={t("meetings.correctLabel")}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            void save();
          }
          if (event.key === "Escape") onClose();
        }}
        className="mt-1 block w-full resize-y rounded-md border border-logo-primary bg-background px-2 py-1 text-sm leading-relaxed focus:outline-none"
      />
      <div className="mt-1.5 flex items-center gap-2">
        <Button variant="primary" size="sm" disabled={saving} onClick={save}>
          {t("meetings.correctSave")}
        </Button>
        <Button variant="secondary" size="sm" onClick={onClose}>
          {t("meetings.cancel")}
        </Button>
      </div>
    </div>
  );
};

interface TranscriptViewProps {
  meetingId: number;
  blocks: Block[];
  gaps: Gap[];
  names: Names;
  onNames: (names: Names) => void;
  selected: number | null;
  onSelect: (id: number | null) => void;
  /** Saves corrected words; rejects when that failed. */
  onCorrect?: (block: Block, text: string) => Promise<void>;
  /** Follow new text while the view is scrolled to the end. */
  live?: boolean;
  emptyText: string;
}

export const TranscriptView: React.FC<TranscriptViewProps> = ({
  meetingId,
  blocks,
  gaps,
  names,
  onNames,
  selected,
  onSelect,
  onCorrect,
  live = false,
  emptyText,
}) => {
  const { t } = useTranslation();
  const scrollRef = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const [correcting, setCorrecting] = useState<number | null>(null);

  const rows: Row[] = [
    ...blocks.map(
      (block): Row => ({ kind: "block", at: block.start_ms, block }),
    ),
    ...gaps.map((gap): Row => ({ kind: "gap", at: gap.start_ms, gap })),
  ].sort((a, b) => a.at - b.at);

  useLayoutEffect(() => {
    const scroll = scrollRef.current;
    if (live && scroll && atEnd.current) scroll.scrollTop = scroll.scrollHeight;
  }, [live, blocks, gaps]);

  return (
    <div
      ref={scrollRef}
      onScroll={(event) => {
        const el = event.currentTarget;
        atEnd.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
      }}
      className="min-h-0 flex-1 overflow-y-auto rounded-lg border border-line bg-background"
    >
      {rows.length === 0 ? (
        <p className="p-6 text-center text-sm text-ink-2">{emptyText}</p>
      ) : (
        <ol
          className="flex flex-col gap-0.5 p-1.5"
          aria-label={t("meetings.transcript")}
        >
          {rows.map((row) =>
            row.kind === "gap" ? (
              <li
                key={`gap-${row.gap.source}-${row.gap.start_ms}`}
                className="mx-2 my-1 rounded-md bg-warning-wash px-3 py-1.5 text-xs text-warning"
              >
                {timestamp(row.gap.start_ms)}{" "}
                {t("meetings.gap", {
                  source: t(`meetings.source.${row.gap.source}`),
                  seconds: Math.max(
                    1,
                    Math.round((row.gap.end_ms - row.gap.start_ms) / 1000),
                  ),
                  reason: row.gap.reason,
                })}
              </li>
            ) : (
              <li key={row.block.id}>
                <div
                  role="button"
                  tabIndex={0}
                  aria-pressed={selected === row.block.id}
                  onClick={() =>
                    onSelect(selected === row.block.id ? null : row.block.id)
                  }
                  onKeyDown={(event) => {
                    if (event.target !== event.currentTarget) return;
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      onSelect(selected === row.block.id ? null : row.block.id);
                    }
                  }}
                  className={`cursor-pointer rounded-md border px-3 py-2 transition-colors focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
                    selected === row.block.id
                      ? "border-logo-primary bg-logo-primary/15"
                      : "border-transparent hover:bg-wash"
                  }`}
                >
                  <div className="flex items-baseline gap-2">
                    <SpeakerName
                      meetingId={meetingId}
                      speakerKey={row.block.speaker_key}
                      names={names}
                      onNames={onNames}
                    />
                    <span className="text-xs tabular-nums text-ink-3">
                      {timestamp(row.block.start_ms)}
                    </span>
                    {onCorrect && correcting !== row.block.id && (
                      <span
                        className="ms-auto self-start"
                        onClick={(event) => event.stopPropagation()}
                      >
                        <IconButton
                          label={t("meetings.correct")}
                          onClick={() => setCorrecting(row.block.id)}
                        >
                          <Pencil className="h-3.5 w-3.5" aria-hidden="true" />
                        </IconButton>
                      </span>
                    )}
                  </div>
                  {onCorrect && correcting === row.block.id ? (
                    <CorrectionField
                      block={row.block}
                      onSave={(text) => onCorrect(row.block, text)}
                      onClose={() => setCorrecting(null)}
                    />
                  ) : (
                    <p
                      className={`mt-0.5 select-text whitespace-pre-wrap break-words text-sm leading-relaxed ${
                        row.block.is_final ? "text-text" : "text-ink-3"
                      }`}
                    >
                      {row.block.text}
                      {!row.block.is_final && (
                        <span
                          aria-hidden="true"
                          className="ml-0.5 inline-block h-3.5 w-0.5 translate-y-0.5 bg-logo-primary motion-safe:animate-pulse"
                        />
                      )}
                    </p>
                  )}
                </div>
              </li>
            ),
          )}
        </ol>
      )}
    </div>
  );
};
