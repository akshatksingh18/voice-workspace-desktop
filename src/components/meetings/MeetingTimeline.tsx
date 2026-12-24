/** Past meetings as a timeline: a day at a time, each at its start time. */
import React from "react";
import { Check, Folder } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { MeetingFolder, MeetingSummary } from "@/bindings";
import { formatDay, formatTime } from "@/utils/dateFormat";
import { FolderMenu } from "./FolderMenu";
import { duration, meetingDays } from "./meetingTranscript";

const Entry: React.FC<{
  meeting: MeetingSummary;
  first: boolean;
  last: boolean;
  folders: MeetingFolder[];
  /** The folder already open, whose name needs no repeating. */
  inFolder: number | null;
  /** Whether it is picked, while several are being picked. */
  picked?: boolean;
  onOpen: () => void;
  onMoved: (folder: number | null) => void;
}> = ({ meeting, first, last, folders, inFolder, picked, onOpen, onMoved }) => {
  const picking = picked !== undefined;
  const { t, i18n } = useTranslation();
  const folder =
    meeting.folder === inFolder
      ? undefined
      : folders.find((other) => other.id === meeting.folder);
  return (
    <div className="flex items-center pe-2 transition-colors first:rounded-t-xl last:rounded-b-xl hover:bg-wash">
      <button
        type="button"
        role={picking ? "checkbox" : undefined}
        aria-checked={picked}
        onClick={onOpen}
        className="flex min-w-0 flex-1 cursor-pointer items-stretch ps-4 text-start focus:outline-none focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-logo-primary"
      >
        <span className="w-[66px] shrink-0 pt-2.5 text-[13px] leading-5 tabular-nums text-ink-2">
          {formatTime(meeting.started_at, i18n.language)}
        </span>
        <span
          className="relative w-6 shrink-0 text-line-strong"
          aria-hidden="true"
        >
          {!first && (
            <span className="absolute start-[7px] top-0 h-4 w-px bg-current" />
          )}
          {!last && (
            <span className="absolute bottom-0 start-[7px] top-4 w-px bg-current" />
          )}
          {picking ? (
            <span
              className={`absolute -start-px top-3 flex h-[17px] w-[17px] items-center justify-center rounded-full border-2 ${
                picked
                  ? "border-background-ui bg-background-ui text-background"
                  : "border-ink-3 bg-background"
              }`}
            >
              {picked && <Check className="h-3 w-3" strokeWidth={3} />}
            </span>
          ) : (
            <span className="absolute start-[3px] top-4 h-[9px] w-[9px] rounded-full border-2 border-ink-3 bg-background" />
          )}
        </span>
        <span className="min-w-0 flex-1 py-2.5">
          <span className="block truncate text-sm font-semibold">
            {meeting.title}
          </span>
          <span className="mt-0.5 flex flex-wrap items-center gap-x-1.5 gap-y-1 text-[13px] text-ink-2">
            <span>
              {meeting.ended_at === null
                ? t("meetings.unfinished")
                : duration(meeting.ended_at - meeting.started_at)}
              {" · "}
              {t("meetings.blocks", { count: meeting.block_count })}
            </span>
            {folder && (
              <span className="flex min-w-0 items-center gap-1">
                <Folder className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                <span className="truncate">{folder.name}</span>
              </span>
            )}
            {meeting.tags.map((tag) => (
              <span
                key={tag}
                className="rounded-md border border-line-strong px-1.5 text-xs leading-[18px]"
              >
                {tag}
              </span>
            ))}
          </span>
        </span>
      </button>
      {!picking && (
        <FolderMenu meetings={[meeting]} folders={folders} onMoved={onMoved} />
      )}
    </div>
  );
};

export const MeetingTimeline: React.FC<{
  meetings: MeetingSummary[];
  /** Whether older meetings are still to come, maybe from the last day. */
  hasMore: boolean;
  folders: MeetingFolder[];
  inFolder: number | null;
  /** The meetings picked so far, while several are being picked. */
  picked: ReadonlySet<number> | null;
  onOpen: (id: number) => void;
  onMoved: (id: number, folder: number | null) => void;
}> = ({ meetings, hasMore, folders, inFolder, picked, onOpen, onMoved }) => {
  const { t, i18n } = useTranslation();
  const days = meetingDays(meetings);
  return (
    <div className="space-y-5">
      {days.map((day, index) => {
        const complete = !hasMore || index < days.length - 1;
        return (
          <section key={day.meetings[0].id}>
            <div className="flex items-baseline justify-between gap-3 pb-1.5 text-[13px] text-ink-2">
              <h4 className="font-medium">
                {formatDay(day.meetings[0].started_at, i18n.language)}
              </h4>
              {complete && day.meetings.length > 1 && (
                <span className="tabular-nums text-ink-3">
                  {t("meetings.dayTotal", {
                    count: day.meetings.length,
                    time: duration(day.ms),
                  })}
                </span>
              )}
            </div>
            <div className="sheet">
              {day.meetings.map((meeting, at) => (
                <Entry
                  key={meeting.id}
                  meeting={meeting}
                  first={at === 0}
                  last={at === day.meetings.length - 1}
                  folders={folders}
                  inFolder={inFolder}
                  picked={picked?.has(meeting.id)}
                  onOpen={() => onOpen(meeting.id)}
                  onMoved={(folder) => onMoved(meeting.id, folder)}
                />
              ))}
            </div>
          </section>
        );
      })}
    </div>
  );
};
