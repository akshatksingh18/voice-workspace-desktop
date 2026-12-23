/**
 * A meeting's blocks and gaps in time order. Click a block to select it for
 * Copy; click a speaker's name to rename that speaker in this meeting; the
 * star marks a block; the pencil corrects a finished meeting's block, gives it to another speaker,
 * splits it, joins it to the one above or deletes it.
 */
import React, {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { ArrowUpToLine, Pencil, Scissors, Star, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type Block, type Gap } from "@/bindings";
import { IconButton } from "../notes/IconButton";
import { errorText, ok } from "../notes/noteBackend";
import { Button } from "../ui/Button";
import {
  speakerChoices,
  speakerName,
  splitAtMatches,
  timestamp,
} from "./meetingTranscript";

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
  const [known, setKnown] = useState<string[]>([]);
  const listId = useId();
  const shown = speakerName(speakerKey, names);

  const open = async () => {
    setEditing(names[speakerKey] ?? "");
    // Without them a name can still be typed.
    const found = await commands.listSpeakerNames();
    if (found.status === "ok") setKnown(found.data);
  };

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
      <>
        <input
          autoFocus
          list={listId}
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
        <datalist id={listId}>
          {known.map((name) => (
            <option key={name} value={name} />
          ))}
        </datalist>
      </>
    );
  }
  return (
    <button
      type="button"
      title={t("meetings.renameHint")}
      onClick={(event) => {
        event.stopPropagation();
        void open();
      }}
      className={`cursor-pointer rounded-md text-sm font-semibold hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
        speakerKey === "you" ? "text-text" : "text-plum"
      }`}
    >
      {shown}
    </button>
  );
};

/** What a finished meeting's block can be changed to; each rejects on failure. */
export interface BlockActions {
  correct: (block: Block, text: string) => Promise<void>;
  move: (block: Block, speakerKey: string) => Promise<void>;
  remove: (block: Block) => Promise<void>;
  /** Resolves to the id of the second half. */
  split: (block: Block, first: string, second: string) => Promise<number>;
  /** Joins it to the block above. */
  join: (block: Block) => Promise<void>;
}

/** A block being corrected: Enter saves, Escape leaves it as it was. */
const CorrectionField: React.FC<{
  block: Block;
  blocks: Block[];
  names: Names;
  actions: BlockActions;
  /** With the block to correct next, if there is one. */
  onClose: (next?: number) => void;
}> = ({ block, blocks, names, actions, onClose }) => {
  const { t } = useTranslation();
  const [text, setText] = useState(block.text);
  const [speaker, setSpeaker] = useState(block.speaker_key);
  const [asking, setAsking] = useState(false);
  const [saving, setSaving] = useState(false);
  const [caret, setCaret] = useState(0);
  const halves = [text.slice(0, caret), text.slice(caret)];
  const { keys, added } = speakerChoices(blocks, names);

  const run = async (change: () => Promise<number | void>) => {
    if (saving) return;
    setSaving(true);
    try {
      onClose((await change()) ?? undefined);
    } catch (error) {
      setSaving(false);
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  const saveSpeaker = async () => {
    if (speaker !== block.speaker_key) await actions.move(block, speaker);
  };
  const saveChanges = async () => {
    const words = text.trim();
    if (words && words !== block.text) await actions.correct(block, words);
    await saveSpeaker();
  };
  const save = () => run(saveChanges);
  // The second half opens next, to say who spoke it.
  const split = () =>
    run(async () => {
      await saveSpeaker();
      return actions.split(block, halves[0], halves[1]);
    });
  const join = () =>
    run(async () => {
      await saveChanges();
      await actions.join(block);
    });

  return (
    <div onClick={(event) => event.stopPropagation()}>
      <textarea
        autoFocus
        value={text}
        readOnly={saving}
        rows={Math.min(8, Math.max(2, Math.ceil(text.length / 80)))}
        aria-label={t("meetings.correctLabel")}
        onChange={(event) => {
          setText(event.target.value);
          setCaret(event.target.selectionStart);
        }}
        onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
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
      {asking ? (
        <div className="mt-1.5 flex flex-wrap items-center gap-2">
          <p className="text-xs text-ink-2">{t("meetings.blockDeleteAsk")}</p>
          <Button
            variant="danger"
            size="sm"
            disabled={saving}
            onClick={() => run(() => actions.remove(block))}
          >
            {t("meetings.blockDelete")}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => setAsking(false)}
          >
            {t("meetings.blockKeep")}
          </Button>
        </div>
      ) : (
        <div className="mt-1.5 flex flex-wrap items-center gap-2">
          <Button variant="primary" size="sm" disabled={saving} onClick={save}>
            {t("meetings.correctSave")}
          </Button>
          <Button variant="secondary" size="sm" onClick={() => onClose()}>
            {t("meetings.cancel")}
          </Button>
          <label className="ms-auto flex items-center gap-1.5 text-xs text-ink-2">
            {t("meetings.spokenBy")}
            <select
              value={speaker}
              disabled={saving}
              onChange={(event) => setSpeaker(event.target.value)}
              className="max-w-40 rounded-md border border-line-strong bg-background px-1.5 py-1 text-xs text-text focus:border-logo-primary focus:outline-none"
            >
              {keys.map((key) => (
                <option key={key} value={key}>
                  {speakerName(key, names)}
                </option>
              ))}
              {added && (
                <option value={added}>
                  {t("meetings.newSpeaker", { name: speakerName(added, {}) })}
                </option>
              )}
            </select>
          </label>
          <IconButton
            label={t("meetings.split")}
            disabled={saving || halves.some((half) => !half.trim())}
            onClick={split}
          >
            <Scissors className="h-3.5 w-3.5" aria-hidden="true" />
          </IconButton>
          <IconButton
            label={t("meetings.join")}
            disabled={saving || blocks[0]?.id === block.id}
            onClick={join}
          >
            <ArrowUpToLine className="h-3.5 w-3.5" aria-hidden="true" />
          </IconButton>
          <IconButton
            label={t("meetings.blockDelete")}
            disabled={saving}
            onClick={() => setAsking(true)}
          >
            <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
          </IconButton>
        </div>
      )}
    </div>
  );
};

interface TranscriptViewProps {
  meetingId: number;
  blocks: Block[];
  gaps: Gap[];
  names: Names;
  onNames: (names: Names) => void;
  /** Ids of the blocks marked as important, and whether to show only those. */
  marks: number[];
  onMark: (blockId: number, marked: boolean) => void;
  onlyMarked?: boolean;
  selected: number | null;
  onSelect: (id: number | null) => void;
  /** For a finished meeting: what its blocks can be changed to. */
  actions?: BlockActions;
  /** Words to mark, and the block to bring into view. */
  find?: string;
  shownMatch?: number | null;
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
  marks,
  onMark,
  onlyMarked = false,
  selected,
  onSelect,
  actions,
  find = "",
  shownMatch = null,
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
  ]
    .filter(
      (row) =>
        !onlyMarked || (row.kind === "block" && marks.includes(row.block.id)),
    )
    .sort((a, b) => a.at - b.at);

  useLayoutEffect(() => {
    const scroll = scrollRef.current;
    if (live && scroll && atEnd.current) scroll.scrollTop = scroll.scrollHeight;
  }, [live, blocks, gaps]);

  useEffect(() => {
    if (shownMatch === null) return;
    scrollRef.current
      ?.querySelector(`[data-block="${shownMatch}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }, [shownMatch, find]);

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
              <li key={row.block.id} data-block={row.block.id}>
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
                    {row.block.is_final && correcting !== row.block.id && (
                      <span
                        className="ms-auto flex self-start"
                        onClick={(event) => event.stopPropagation()}
                      >
                        <IconButton
                          label={t("meetings.mark")}
                          pressed={marks.includes(row.block.id)}
                          onClick={() =>
                            onMark(row.block.id, !marks.includes(row.block.id))
                          }
                        >
                          <Star
                            className={`h-3.5 w-3.5 ${
                              marks.includes(row.block.id)
                                ? "fill-current text-logo-primary"
                                : ""
                            }`}
                            aria-hidden="true"
                          />
                        </IconButton>
                        {actions && (
                          <IconButton
                            label={t("meetings.correct")}
                            onClick={() => setCorrecting(row.block.id)}
                          >
                            <Pencil
                              className="h-3.5 w-3.5"
                              aria-hidden="true"
                            />
                          </IconButton>
                        )}
                      </span>
                    )}
                  </div>
                  {actions && correcting === row.block.id ? (
                    <CorrectionField
                      block={row.block}
                      blocks={blocks}
                      names={names}
                      actions={actions}
                      onClose={(next) => setCorrecting(next ?? null)}
                    />
                  ) : (
                    <p
                      className={`mt-0.5 select-text whitespace-pre-wrap break-words text-sm leading-relaxed ${
                        row.block.is_final ? "text-text" : "text-ink-3"
                      }`}
                    >
                      {splitAtMatches(row.block.text, find).map(
                        (piece, index) =>
                          index % 2 ? (
                            <mark
                              key={index}
                              className={`rounded-sm text-text ${
                                row.block.id === shownMatch
                                  ? "bg-logo-primary/50"
                                  : "bg-logo-primary/20"
                              }`}
                            >
                              {piece}
                            </mark>
                          ) : (
                            piece
                          ),
                      )}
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
