/** The meeting being transcribed: its clock, meters, controls and blocks. */
import React, { useEffect, useRef, useState } from "react";
import { Pause, Play, Square } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  commands,
  events,
  type Gap,
  type MeetingStatus,
  type MeetingUpdateKind,
  type Source,
} from "@/bindings";
import { Button } from "../ui/Button";
import { errorText, ok } from "../notes/noteBackend";
import {
  applyChange,
  duration,
  emptyTranscript,
  fromBlocks,
} from "./meetingTranscript";
import { changeMark, CopyBar, TitleField } from "./meetingParts";
import { MeetingNotes } from "./MeetingNotes";
import { TranscriptView, type Names } from "./TranscriptView";

/** RMS to a bar width: -60 dB is empty, 0 dB is full. */
const levelWidth = (level: number) => {
  if (level <= 0) return 0;
  const db = 20 * Math.log10(level);
  return Math.min(1, Math.max(0, (db + 60) / 60));
};

const Meter: React.FC<{ label: string; level: number }> = ({
  label,
  level,
}) => (
  <div className="flex min-w-0 flex-1 items-center gap-2">
    <span className="shrink-0 text-xs text-ink-2">{label}</span>
    <div
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(levelWidth(level) * 100)}
      className="h-1.5 min-w-12 flex-1 overflow-hidden rounded-full bg-wash"
    >
      <div
        className="h-full rounded-full bg-logo-primary transition-[width] duration-100"
        style={{ width: `${levelWidth(level) * 100}%` }}
      />
    </div>
  </div>
);

/** How much of a recording opened as a meeting is transcribed. */
const Progress: React.FC<{ doneMs: number; fileMs: number }> = ({
  doneMs,
  fileMs,
}) => {
  const { t } = useTranslation();
  const percent = fileMs
    ? Math.min(100, Math.round((doneMs / fileMs) * 100))
    : 0;
  return (
    <div className="flex min-w-0 flex-1 items-center gap-2">
      <span className="shrink-0 text-xs tabular-nums text-ink-2">
        {t("meetings.progress", {
          done: duration(doneMs),
          total: duration(fileMs),
        })}
      </span>
      <div
        role="progressbar"
        aria-label={t("meetings.transcribing")}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        className="h-1.5 min-w-12 flex-1 overflow-hidden rounded-full bg-wash"
      >
        <div
          className="h-full rounded-full bg-logo-primary transition-[width]"
          style={{ width: `${percent}%` }}
        />
      </div>
    </div>
  );
};

const sameGap = (a: Gap, b: Gap) =>
  a.source === b.source && a.start_ms === b.start_ms;

export const LiveMeeting: React.FC<{
  status: MeetingStatus;
  onEnded: (meetingId: number) => void;
}> = ({ status, onEnded }) => {
  const { t } = useTranslation();
  const [meeting, setMeeting] = useState(status.meeting);
  const [paused, setPaused] = useState(status.paused);
  const [transcript, setTranscript] = useState(emptyTranscript);
  const [gaps, setGaps] = useState<Gap[]>(status.meeting.gaps);
  const [names, setNames] = useState<Names>({});
  const [marks, setMarks] = useState<number[]>([]);
  const [doneMs, setDoneMs] = useState(status.done_ms);
  const [levels, setLevels] = useState<Record<Source, number>>({
    mic: 0,
    system: 0,
  });
  const [selected, setSelected] = useState<number | null>(null);
  const [busy, setBusy] = useState<"pause" | "stop" | null>(null);
  const [now, setNow] = useState(Date.now);
  const ended = useRef(onEnded);
  ended.current = onEnded;
  const id = status.meeting.id;
  const fileMs = status.file_ms;

  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);

  useEffect(() => {
    let live = true;
    // Updates that arrive before the saved blocks load wait for them.
    let waiting: MeetingUpdateKind[] | null = [];
    const handle = (update: MeetingUpdateKind) => {
      switch (update.kind) {
        case "block":
          setTranscript((shown) => applyChange(shown, update.change));
          break;
        case "gap":
          // A gap still open is sent again as it grows.
          setGaps((shown) => [
            ...shown.filter((gap) => !sameGap(gap, update.gap)),
            update.gap,
          ]);
          break;
        case "paused":
          setPaused(update.paused);
          break;
        case "level":
          setLevels((shown) => ({ ...shown, [update.source]: update.level }));
          break;
        case "marked":
          setMarks((shown) => [
            ...shown.filter((marked) => marked !== update.block_id),
            update.block_id,
          ]);
          break;
        case "progress":
          setDoneMs(update.done_ms);
          break;
        case "ended":
          ended.current(update.meeting.id);
          break;
      }
    };
    const unlisten = events.meetingUpdate.listen(({ payload }) => {
      if (!live || payload.meeting_id !== id) return;
      if (waiting) waiting.push(payload.update);
      else handle(payload.update);
    });
    const release = () => {
      const queued = waiting ?? [];
      waiting = null;
      queued.forEach(handle);
    };
    commands
      .getMeeting(id)
      .then(ok)
      .then((saved) => {
        if (!live) return;
        setTranscript(fromBlocks(saved.blocks));
        setNames(saved.names);
        setMarks(saved.marks);
        setGaps((shown) => [
          ...saved.meeting.gaps,
          ...shown.filter(
            (gap) => !saved.meeting.gaps.some((g) => sameGap(g, gap)),
          ),
        ]);
        release();
      })
      .catch((error) => {
        console.error("Failed to load the meeting:", error);
        if (live) release();
      });
    return () => {
      live = false;
      unlisten.then((stop) => stop());
    };
  }, [id]);

  const mark = async (blockId: number, marked: boolean) => {
    try {
      setMarks(await changeMark(id, marks, blockId, marked));
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  const togglePause = async () => {
    setBusy("pause");
    try {
      ok(await commands.pauseMeeting(!paused));
      setPaused(!paused);
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
    setBusy(null);
  };

  const stop = async () => {
    setBusy("stop");
    try {
      const done = ok(await commands.stopMeeting());
      ended.current(done.id);
    } catch (error) {
      setBusy(null);
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex items-center gap-3">
        <TitleField meeting={meeting} onMeeting={setMeeting} />
        <span
          className={`flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium tabular-nums ${
            paused
              ? "bg-warning-wash text-warning"
              : fileMs === null
                ? "bg-error-wash text-error"
                : "bg-wash text-ink-2"
          }`}
        >
          <span
            aria-hidden="true"
            className={`h-2 w-2 rounded-full ${
              paused
                ? "bg-warning"
                : `${fileMs === null ? "bg-error" : "bg-logo-primary"} motion-safe:animate-pulse`
            }`}
          />
          {paused
            ? t("meetings.paused")
            : fileMs === null
              ? t("meetings.recording")
              : t("meetings.transcribing")}
          {fileMs === null && <span>{duration(now - meeting.started_at)}</span>}
        </span>
      </div>
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 rounded-lg border border-line px-3 py-2">
        {fileMs === null ? (
          meeting.sources.map((source) => (
            <Meter
              key={source}
              label={t(`meetings.meter.${source}`)}
              level={paused ? 0 : levels[source]}
            />
          ))
        ) : (
          <Progress doneMs={doneMs} fileMs={fileMs} />
        )}
        <div className="ml-auto flex shrink-0 items-center gap-2">
          <Button
            variant="secondary"
            size="sm"
            disabled={busy !== null}
            onClick={togglePause}
            className="flex items-center gap-1.5"
          >
            {paused ? (
              <Play className="h-3.5 w-3.5" aria-hidden="true" />
            ) : (
              <Pause className="h-3.5 w-3.5" aria-hidden="true" />
            )}
            <span>{paused ? t("meetings.resume") : t("meetings.pause")}</span>
          </Button>
          <Button
            variant="danger"
            size="sm"
            disabled={busy !== null}
            onClick={stop}
            className="flex items-center gap-1.5"
          >
            <Square className="h-3.5 w-3.5" aria-hidden="true" />
            <span>
              {busy === "stop" ? t("meetings.finishing") : t("meetings.stop")}
            </span>
          </Button>
        </div>
      </div>
      <CopyBar
        blocks={transcript.blocks}
        names={names}
        selected={selected}
        onClear={() => setSelected(null)}
      />
      <TranscriptView
        meetingId={id}
        blocks={transcript.blocks}
        gaps={gaps}
        names={names}
        onNames={setNames}
        marks={marks}
        onMark={mark}
        selected={selected}
        onSelect={setSelected}
        live
        emptyText={
          fileMs !== null
            ? t("meetings.transcribingEmpty")
            : paused
              ? t("meetings.pausedEmpty")
              : t("meetings.listening")
        }
      />
      <MeetingNotes meeting={meeting} running />
    </div>
  );
};
