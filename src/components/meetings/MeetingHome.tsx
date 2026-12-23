/** Start a meeting, or open a past one. */
import React, { useCallback, useEffect, useRef, useState } from "react";
import { Download, FileAudio, Mic, MonitorSpeaker } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type MeetingStatus, type MeetingSummary } from "@/bindings";
import { formatDateTime } from "@/utils/dateFormat";
import { pickMediaFile } from "../settings/history/transcribeFiles";
import { Alert } from "../ui/Alert";
import { Button } from "../ui/Button";
import { errorText, ok } from "../notes/noteBackend";
import { Chip } from "../notes/TagField";
import { duration } from "./meetingTranscript";
import { SpeakerModel } from "./SpeakerModel";

const PAGE_SIZE = 30;
const SEARCH_DELAY_MS = 200;

const SourceChoice: React.FC<{
  checked: boolean;
  onChange: (checked: boolean) => void;
  icon: React.ReactNode;
  title: string;
  detail: string;
}> = ({ checked, onChange, icon, title, detail }) => (
  <label
    className={`flex flex-1 cursor-pointer items-center gap-2.5 rounded-lg border px-3 py-2 transition-colors ${
      checked ? "border-logo-primary bg-logo-primary/10" : "border-line-strong"
    }`}
  >
    <input
      type="checkbox"
      checked={checked}
      onChange={(event) => onChange(event.target.checked)}
      className="h-4 w-4 cursor-pointer accent-logo-primary"
    />
    <span className="text-ink-2" aria-hidden="true">
      {icon}
    </span>
    <span className="flex flex-col">
      <span className="text-sm font-medium">{title}</span>
      <span className="text-xs text-ink-3">{detail}</span>
    </span>
  </label>
);

const StartCard: React.FC<{ onStarted: (status: MeetingStatus) => void }> = ({
  onStarted,
}) => {
  const { t } = useTranslation();
  const [title, setTitle] = useState("");
  const [microphone, setMicrophone] = useState(true);
  const [systemAudio, setSystemAudio] = useState(true);
  const [starting, setStarting] = useState(false);
  const [reading, setReading] = useState(false);
  const busy = starting || reading;

  const start = async () => {
    setStarting(true);
    try {
      const meeting = ok(
        await commands.startMeeting(title.trim(), microphone, systemAudio),
      );
      onStarted({ meeting, paused: false, file_ms: null, done_ms: 0 });
    } catch (error) {
      setStarting(false);
      toast.error(t("meetings.startFailed", { error: errorText(error) }));
    }
  };

  const openRecording = async () => {
    setReading(true);
    try {
      const path = await pickMediaFile();
      if (path) onStarted(ok(await commands.startMeetingFromFile(path)));
    } catch (error) {
      toast.error(t("meetings.recordingFailed", { error: errorText(error) }));
    }
    setReading(false);
  };

  return (
    <section className="on-band flex flex-col gap-3 rounded-xl bg-band p-4 min-[800px]:sticky min-[800px]:top-6 min-[800px]:w-[300px] min-[800px]:shrink-0">
      <h2 className="font-display text-[20px] font-semibold leading-tight">
        {t("meetings.newMeeting")}
      </h2>
      <input
        value={title}
        maxLength={200}
        onChange={(event) => setTitle(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !busy && (microphone || systemAudio))
            start();
        }}
        placeholder={t("meetings.titlePlaceholder")}
        aria-label={t("meetings.titleLabel")}
        className="w-full rounded-lg border border-line-strong bg-background px-3 py-1.5 text-sm focus:border-logo-primary focus:outline-none"
      />
      <div className="flex flex-wrap gap-2 min-[800px]:flex-col">
        <SourceChoice
          checked={microphone}
          onChange={setMicrophone}
          icon={<Mic className="h-4 w-4" />}
          title={t("meetings.source.mic")}
          detail={t("meetings.sourceDetail.mic")}
        />
        <SourceChoice
          checked={systemAudio}
          onChange={setSystemAudio}
          icon={<MonitorSpeaker className="h-4 w-4" />}
          title={t("meetings.source.system")}
          detail={t("meetings.sourceDetail.system")}
        />
      </div>
      {systemAudio && <SpeakerModel />}
      <Button
        variant="signal"
        size="lg"
        disabled={busy || !(microphone || systemAudio)}
        onClick={start}
      >
        {starting ? t("meetings.starting") : t("meetings.start")}
      </Button>
      <p className="text-[13px] leading-snug text-ink-2">
        {t("meetings.startHint")}
      </p>
      <Button
        variant="secondary"
        size="sm"
        disabled={busy}
        onClick={openRecording}
        title={t("meetings.openRecordingHint")}
        className="flex items-center justify-center gap-1.5"
      >
        <FileAudio className="h-4 w-4" aria-hidden="true" />
        <span>
          {reading ? t("meetings.reading") : t("meetings.openRecording")}
        </span>
      </Button>
    </section>
  );
};

const MeetingRow: React.FC<{ meeting: MeetingSummary; onOpen: () => void }> = ({
  meeting,
  onOpen,
}) => {
  const { t, i18n } = useTranslation();
  const date = formatDateTime(
    String(Math.floor(meeting.started_at / 1000)),
    i18n.language,
  );
  return (
    <button
      type="button"
      onClick={onOpen}
      className="block w-full cursor-pointer px-4 py-2.5 text-start transition-colors hover:bg-wash focus:outline-none focus-visible:bg-wash"
    >
      <span className="flex items-baseline justify-between gap-3">
        <span className="truncate text-sm font-semibold">{meeting.title}</span>
        <span className="shrink-0 font-display text-[13px] text-ink-2">
          {date}
        </span>
      </span>
      <span className="mt-0.5 block text-[13px] text-ink-2">
        {meeting.ended_at === null
          ? t("meetings.unfinished")
          : duration(meeting.ended_at - meeting.started_at)}
        {" · "}
        {t("meetings.blocks", { count: meeting.block_count })}
        {meeting.tags.map((tag) => (
          <span
            key={tag}
            className="ms-1.5 rounded-md border border-line-strong px-1.5"
          >
            {tag}
          </span>
        ))}
      </span>
    </button>
  );
};

export const MeetingHome: React.FC<{
  onStarted: (status: MeetingStatus) => void;
  onOpen: (id: number, search?: string) => void;
}> = ({ onStarted, onOpen }) => {
  const { t } = useTranslation();
  const [search, setSearch] = useState("");
  const [query, setQuery] = useState<string | null>(null);
  const [tags, setTags] = useState<string[]>([]);
  const [tag, setTag] = useState<string | null>(null);
  const [meetings, setMeetings] = useState<MeetingSummary[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [state, setState] = useState<"loading" | "ready" | "failed">("loading");
  const request = useRef(0);

  const load = useCallback(
    async (offset: number) => {
      const current = ++request.current;
      try {
        const page = ok(
          await commands.listMeetings(query, tag, offset, PAGE_SIZE),
        );
        if (current !== request.current) return;
        setMeetings((shown) => {
          if (offset === 0) return page.meetings;
          const ids = new Set(shown.map((meeting) => meeting.id));
          return [...shown, ...page.meetings.filter((m) => !ids.has(m.id))];
        });
        setHasMore(page.has_more);
        setState("ready");
      } catch (error) {
        if (current !== request.current) return;
        console.error("Failed to load meetings:", error);
        setState("failed");
      }
    },
    [query, tag],
  );

  // This page opens afresh after a meeting, where tags change. Without them
  // the list still works.
  useEffect(() => {
    let open = true;
    commands.listMeetingTags().then((found) => {
      if (open && found.status === "ok") setTags(found.data);
    });
    return () => {
      open = false;
    };
  }, []);

  useEffect(() => {
    load(0);
    return () => {
      request.current++;
    };
  }, [load]);

  useEffect(() => {
    const wanted = search.trim() || null;
    if (wanted === query) return;
    const timer = setTimeout(() => setQuery(wanted), SEARCH_DELAY_MS);
    return () => clearTimeout(timer);
  }, [search, query]);

  const exportAll = async () => {
    try {
      const count = ok(await commands.exportAllMeetings());
      if (count !== null) toast.success(t("meetings.exportedAll", { count }));
    } catch (error) {
      toast.error(t("meetings.exportAllFailed", { error: errorText(error) }));
    }
  };

  return (
    <div className="flex flex-col gap-6 min-[800px]:flex-row-reverse min-[800px]:items-start">
      <StartCard onStarted={onStarted} />
      <div className="flex min-w-0 flex-1 flex-col gap-3">
        <div className="flex min-h-8 items-center justify-between gap-3">
          <h3 className="font-display text-[18px] font-semibold leading-snug">
            {t("meetings.past")}
          </h3>
          {(meetings.length > 0 || query || tag) && (
            <Button
              onClick={exportAll}
              variant="secondary"
              size="sm"
              title={t("meetings.exportAllHint")}
              className="flex items-center gap-2"
            >
              <Download className="h-4 w-4" aria-hidden="true" />
              <span>{t("meetings.exportAll")}</span>
            </Button>
          )}
        </div>
        <input
          type="search"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          placeholder={t("meetings.search")}
          aria-label={t("meetings.search")}
          className="w-full rounded-lg border border-line-strong bg-background px-3 py-1.5 text-sm focus:border-logo-primary focus:outline-none"
        />
        {tags.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {tags.map((name) => (
              <Chip
                key={name}
                on={tag === name}
                onClick={() => setTag(tag === name ? null : name)}
              >
                {name}
              </Chip>
            ))}
          </div>
        )}
        {state === "failed" ? (
          <>
            <Alert variant="error">{t("meetings.loadFailed")}</Alert>
            <div>
              <Button variant="secondary" size="sm" onClick={() => load(0)}>
                {t("meetings.tryAgain")}
              </Button>
            </div>
          </>
        ) : (
          state === "ready" && (
            <div className="sheet min-h-0 overflow-y-auto">
              {meetings.length === 0 ? (
                <p className="p-6 text-center text-sm text-ink-2">
                  {query || tag ? t("meetings.noMatch") : t("meetings.empty")}
                </p>
              ) : (
                <div className="divide-y divide-line">
                  {meetings.map((meeting) => (
                    <MeetingRow
                      key={meeting.id}
                      meeting={meeting}
                      onOpen={() => onOpen(meeting.id, query ?? undefined)}
                    />
                  ))}
                </div>
              )}
              {hasMore && (
                <div className="border-t border-line p-2 text-center">
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => load(meetings.length)}
                  >
                    {t("meetings.showMore")}
                  </Button>
                </div>
              )}
            </div>
          )
        )}
      </div>
    </div>
  );
};
