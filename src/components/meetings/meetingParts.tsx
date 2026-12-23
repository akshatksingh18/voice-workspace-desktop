/** Pieces the live and past meeting views share. */
import React, { useEffect, useState } from "react";
import { Copy } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type Block, type Meeting } from "@/bindings";
import { copyToClipboard } from "../settings/history/clipboard";
import { Button } from "../ui/Button";
import { errorText, ok } from "../notes/noteBackend";
import { blockText, transcriptText } from "./meetingTranscript";
import type { Names } from "./TranscriptView";

/** The meeting's title, renamed where it is shown. */
export const TitleField: React.FC<{
  meeting: Meeting;
  onMeeting: (meeting: Meeting) => void;
}> = ({ meeting, onMeeting }) => {
  const { t } = useTranslation();
  const [title, setTitle] = useState(meeting.title);
  useEffect(() => setTitle(meeting.title), [meeting.title]);

  const save = async () => {
    const wanted = title.trim();
    if (!wanted || wanted === meeting.title) {
      setTitle(meeting.title);
      return;
    }
    try {
      onMeeting(ok(await commands.renameMeeting(meeting.id, wanted)));
    } catch (error) {
      setTitle(meeting.title);
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  return (
    <input
      value={title}
      maxLength={200}
      aria-label={t("meetings.titleLabel")}
      onChange={(event) => setTitle(event.target.value)}
      onBlur={save}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key === "Escape") {
          setTitle(meeting.title);
          event.currentTarget.blur();
        }
      }}
      className="min-w-0 flex-1 truncate rounded-md border border-transparent bg-transparent px-1 text-lg font-semibold hover:border-line-strong focus:border-logo-primary focus:outline-none"
    />
  );
};

/** Marks a block, or takes its mark off; resolves to the marks after it. */
export const changeMark = async (
  meetingId: number,
  marks: number[],
  blockId: number,
  marked: boolean,
): Promise<number[]> => {
  ok(await commands.markMeetingBlock(meetingId, blockId, marked));
  const others = marks.filter((id) => id !== blockId);
  return marked ? [...others, blockId] : others;
};

/** Copy block when one is selected, else Copy all. */
export const CopyBar: React.FC<{
  blocks: Block[];
  names: Names;
  selected: number | null;
  onClear: () => void;
}> = ({ blocks, names, selected, onClear }) => {
  const { t } = useTranslation();
  const block = blocks.find((b) => b.id === selected) ?? null;
  const hasText = blocks.some((b) => b.text);

  const copy = async () => {
    const text = block
      ? blockText(block, names)
      : transcriptText(blocks, names);
    if (await copyToClipboard(text)) {
      toast.success(
        block ? t("meetings.copiedBlock") : t("meetings.copiedAll"),
      );
    } else {
      toast.error(t("meetings.copyFailed"));
    }
  };

  return (
    <div className="flex items-center justify-between gap-3 px-1">
      <p className="text-xs text-ink-3">
        {block ? t("meetings.blockSelected") : t("meetings.copyHint")}
      </p>
      <div className="flex shrink-0 items-center gap-2">
        {block && (
          <Button variant="ghost" size="sm" onClick={onClear}>
            {t("meetings.clearSelection")}
          </Button>
        )}
        <Button
          variant="secondary"
          size="sm"
          disabled={!hasText}
          onClick={copy}
          className="flex items-center gap-2"
        >
          <Copy className="h-3.5 w-3.5" aria-hidden="true" />
          <span>{block ? t("meetings.copyBlock") : t("meetings.copyAll")}</span>
        </Button>
      </div>
    </div>
  );
};
