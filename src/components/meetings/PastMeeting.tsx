/** A finished meeting: read, search, copy, correct, export or delete it. */
import React, { useCallback, useEffect, useRef, useState } from "react";
import { ArrowLeft, Download, Star, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  commands,
  type Block,
  type MeetingFolder,
  type MeetingTranscript,
} from "@/bindings";
import { formatDateTime } from "@/utils/dateFormat";
import { Alert } from "../ui/Alert";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { IconButton } from "../notes/IconButton";
import { errorText, ok } from "../notes/noteBackend";
import type { NoteDraft } from "../notes/noteDraft";
import { TagField } from "../notes/TagField";
import {
  duration,
  fromBlocks,
  hasMatch,
  speakerName,
  talkTime,
} from "./meetingTranscript";
import { changeMark, CopyBar, TitleField } from "./meetingParts";
import { MeetingNotes } from "./MeetingNotes";
import { FindBar } from "./FindBar";
import { FolderMenu } from "./FolderMenu";
import { TranscriptView, type BlockActions } from "./TranscriptView";

export const PastMeeting: React.FC<{
  id: number;
  /** What the list was searched for, looked for in the transcript too. */
  search?: string;
  folders: MeetingFolder[];
  reloadFolders: () => void;
  onClose: () => void;
}> = ({ id, search = "", folders, reloadFolders, onClose }) => {
  const { t, i18n } = useTranslation();
  const [saved, setSaved] = useState<MeetingTranscript | null>(null);
  const [failed, setFailed] = useState(false);
  const [selected, setSelected] = useState<number | null>(null);
  const [asking, setAsking] = useState(false);
  const [onlyMarked, setOnlyMarked] = useState(false);
  const [find, setFind] = useState(search);
  const [match, setMatch] = useState<number | null>(null);
  const notes = useRef<NoteDraft | null>(null);

  const load = useCallback(async () => {
    setFailed(false);
    try {
      const found = ok(await commands.getMeeting(id));
      // The list may have matched the title, or words that are far apart.
      if (!found.blocks.some((block) => hasMatch(block.text, search))) {
        setFind("");
      }
      setSaved(found);
    } catch (error) {
      console.error("Failed to load the meeting:", error);
      setFailed(true);
    }
  }, [id, search]);

  useEffect(() => {
    load();
  }, [load]);

  const remove = async () => {
    setAsking(false);
    try {
      ok(await commands.deleteMeeting(id));
      toast.success(t("meetings.deleted"));
      onClose();
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  const change = (block: Block, fields: Partial<Block>) =>
    setSaved(
      (shown) =>
        shown && {
          ...shown,
          blocks: shown.blocks.map((other) =>
            other.id === block.id ? { ...other, ...fields } : other,
          ),
        },
    );

  const actions: BlockActions = {
    correct: async (block, text) => {
      const saved = await commands.correctMeetingBlock(id, block.id, text);
      change(block, { text: ok(saved) });
    },
    move: async (block, speakerKey) => {
      ok(await commands.moveMeetingBlock(id, block.id, speakerKey));
      change(block, { speaker_key: speakerKey });
    },
    remove: async (block) => {
      ok(await commands.deleteMeetingBlock(id, block.id));
      setSelected((shown) => (shown === block.id ? null : shown));
      setSaved(
        (shown) =>
          shown && {
            ...shown,
            blocks: shown.blocks.filter((other) => other.id !== block.id),
            marks: shown.marks.filter((marked) => marked !== block.id),
          },
      );
    },
    split: async (block, first, second) => {
      const added = ok(
        await commands.splitMeetingBlock(id, block.id, first, second),
      );
      change(block, { text: first.trim(), end_ms: added.start_ms });
      setSaved(
        (shown) =>
          shown && {
            ...shown,
            blocks: fromBlocks([...shown.blocks, added]).blocks,
          },
      );
      return added.id;
    },
    join: async (block) => {
      const joined = ok(await commands.joinMeetingBlock(id, block.id));
      setSelected((shown) => (shown === block.id ? null : shown));
      change(joined, joined);
      setSaved(
        (shown) =>
          shown && {
            ...shown,
            blocks: shown.blocks.filter((other) => other.id !== block.id),
            // A mark goes to the block it was joined to.
            marks: shown.marks.map((marked) =>
              marked === block.id ? joined.id : marked,
            ),
          },
      );
    },
  };

  const mark = async (blockId: number, marked: boolean) => {
    if (!saved) return;
    try {
      const marks = await changeMark(id, saved.marks, blockId, marked);
      setSaved((shown) => shown && { ...shown, marks });
      // Nothing is left to show with the last mark gone.
      if (marks.length === 0) setOnlyMarked(false);
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  const setTags = async (wanted: string[]) => {
    try {
      const tags = ok(await commands.tagMeeting(id, wanted));
      setSaved((shown) => shown && { ...shown, tags });
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  const save = async (subtitles: boolean) => {
    try {
      await notes.current?.flush();
      if (ok(await commands.exportMeeting(id, subtitles))) {
        toast.success(t("meetings.exported"));
      }
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  const meeting = saved?.meeting;
  const hasText = saved?.blocks.some((block) => block.text) ?? false;
  const filtered = onlyMarked && saved !== null && saved.marks.length > 0;
  const blocks = (saved?.blocks ?? []).filter(
    (block) => !filtered || saved?.marks.includes(block.id),
  );
  const talked = talkTime(saved?.blocks ?? []);

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex items-center justify-between">
        <Button
          variant="ghost"
          size="sm"
          onClick={onClose}
          className="flex items-center gap-1.5"
        >
          <ArrowLeft className="h-4 w-4" aria-hidden="true" />
          <span>{t("meetings.back")}</span>
        </Button>
        {meeting && (
          <div className="flex items-center gap-2">
            <span className="flex items-center gap-1.5 text-xs text-ink-3">
              <Download className="h-3.5 w-3.5" aria-hidden="true" />
              {t("meetings.export")}
            </span>
            <Button
              variant="secondary"
              size="sm"
              disabled={!hasText}
              onClick={() => save(false)}
            >
              {t("meetings.exportText")}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!hasText}
              onClick={() => save(true)}
            >
              {t("meetings.exportSubtitles")}
            </Button>
            <IconButton
              label={t("meetings.delete")}
              onClick={() => setAsking(true)}
            >
              <Trash2 className="h-4 w-4" aria-hidden="true" />
            </IconButton>
          </div>
        )}
      </div>
      {failed && (
        <>
          <Alert variant="error">{t("meetings.openFailed")}</Alert>
          <div>
            <Button variant="secondary" size="sm" onClick={load}>
              {t("meetings.tryAgain")}
            </Button>
          </div>
        </>
      )}
      {saved && meeting && (
        <>
          <div className="flex items-center gap-3">
            <TitleField
              meeting={meeting}
              onMeeting={(renamed) => setSaved({ ...saved, meeting: renamed })}
            />
            <span className="shrink-0 rounded-full bg-wash px-2.5 py-0.5 text-xs tabular-nums text-ink-2">
              {formatDateTime(
                String(Math.floor(meeting.started_at / 1000)),
                i18n.language,
              )}
              {meeting.ended_at !== null &&
                ` · ${duration(meeting.ended_at - meeting.started_at)}`}
            </span>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
            <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
              <FolderMenu
                side="start"
                label={
                  folders.find((folder) => folder.id === saved.folder)?.name ??
                  t("meetings.folders.add")
                }
                meetings={[{ id, folder: saved.folder }]}
                folders={folders}
                onMoved={(folder) => {
                  setSaved((shown) => shown && { ...shown, folder });
                  // One may have just been made.
                  reloadFolders();
                }}
              />
              <TagField tags={saved.tags} onChange={setTags} />
            </div>
            {saved.marks.length > 0 && (
              <Button
                variant={filtered ? "primary-soft" : "ghost"}
                size="sm"
                aria-pressed={filtered}
                onClick={() => setOnlyMarked(!filtered)}
                className="flex items-center gap-1.5"
              >
                <Star className="h-3.5 w-3.5" aria-hidden="true" />
                <span>
                  {t("meetings.onlyMarked", { count: saved.marks.length })}
                </span>
              </Button>
            )}
          </div>
          {talked.length > 1 && (
            <p className="px-1 text-xs text-ink-2">
              {t("meetings.talkTime")}{" "}
              {talked
                .map(
                  ({ speakerKey, ms, percent }) =>
                    `${speakerName(speakerKey, saved.names)} ${percent}% (${duration(ms)})`,
                )
                .join(" · ")}
            </p>
          )}
          <CopyBar
            blocks={blocks}
            names={saved.names}
            selected={selected}
            onClear={() => setSelected(null)}
          />
          {hasText && (
            <FindBar
              blocks={blocks}
              find={find}
              onFind={(wanted) => {
                setFind(wanted);
                // A new search starts at its first match.
                setMatch(null);
              }}
              match={match}
              onMatch={setMatch}
            />
          )}
          <TranscriptView
            meetingId={id}
            blocks={saved.blocks}
            onlyMarked={filtered}
            marks={saved.marks}
            onMark={mark}
            gaps={meeting.gaps}
            names={saved.names}
            onNames={(names) => setSaved({ ...saved, names })}
            selected={selected}
            onSelect={setSelected}
            actions={actions}
            find={find.trim()}
            shownMatch={match}
            emptyText={t("meetings.nothingHeard")}
          />
          <MeetingNotes meeting={meeting} draftRef={notes} />
        </>
      )}
      <Dialog
        open={asking}
        title={t("meetings.deleteTitle")}
        closeLabel={t("meetings.cancel")}
        onOpenChange={setAsking}
        footer={
          <>
            <Button variant="secondary" onClick={() => setAsking(false)}>
              {t("meetings.cancel")}
            </Button>
            <Button variant="danger" onClick={remove}>
              {t("meetings.delete")}
            </Button>
          </>
        }
      >
        <p className="text-sm text-ink-2">{t("meetings.deleteBody")}</p>
      </Dialog>
    </div>
  );
};
