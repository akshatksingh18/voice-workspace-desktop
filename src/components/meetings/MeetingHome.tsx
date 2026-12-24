/** Start a meeting, or open a past one. */
import React, { useCallback, useEffect, useRef, useState } from "react";
import { Download, FileAudio, Folder, Mic, MonitorSpeaker } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  commands,
  type MeetingFolder,
  type MeetingStatus,
  type MeetingSummary,
} from "@/bindings";
import { pickMediaFile } from "../settings/history/transcribeFiles";
import { Alert } from "../ui/Alert";
import { Button } from "../ui/Button";
import { errorText, ok } from "../notes/noteBackend";
import { Chip } from "../notes/TagField";
import { FolderHeading, FolderTiles } from "./MeetingFolders";
import { MeetingTimeline } from "./MeetingTimeline";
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
      checked ? "border-ink-3 bg-background" : "border-line-strong"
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

const StartCard: React.FC<{
  /** The open folder, which the meeting goes into. */
  folder?: MeetingFolder;
  onStarted: (status: MeetingStatus) => void;
}> = ({ folder, onStarted }) => {
  const { t } = useTranslation();
  const [title, setTitle] = useState("");
  const [microphone, setMicrophone] = useState(true);
  const [systemAudio, setSystemAudio] = useState(true);
  const [starting, setStarting] = useState(false);
  const [reading, setReading] = useState(false);
  const busy = starting || reading;

  // The meeting runs either way; only its folder can fail here.
  const file = async (id: number) => {
    if (!folder) return;
    const filed = await commands.fileMeeting(id, folder.id);
    if (filed.status === "error") {
      toast.error(t("meetings.failed", { error: filed.error }));
    }
  };

  const start = async () => {
    setStarting(true);
    try {
      const meeting = ok(
        await commands.startMeeting(title.trim(), microphone, systemAudio),
      );
      await file(meeting.id);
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
      if (path) {
        const status = ok(await commands.startMeetingFromFile(path));
        await file(status.meeting.id);
        onStarted(status);
      }
    } catch (error) {
      toast.error(t("meetings.recordingFailed", { error: errorText(error) }));
    }
    setReading(false);
  };

  return (
    <section className="flex flex-col gap-3 rounded-panel bg-hero p-5 min-[940px]:sticky min-[940px]:top-6 min-[940px]:w-[300px] min-[940px]:shrink-0">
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
      <div className="flex flex-wrap gap-2 min-[940px]:flex-col">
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
      {folder && (
        <p className="flex min-w-0 items-center gap-1.5 text-[13px] text-ink-2">
          <Folder className="h-4 w-4 shrink-0" aria-hidden="true" />
          <span className="truncate">
            {t("meetings.folders.goesIn", { name: folder.name })}
          </span>
        </p>
      )}
      <Button
        variant="primary"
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

export const MeetingHome: React.FC<{
  /** The open folder, kept while a meeting from it is read. */
  folder: number | null;
  onFolder: (folder: number | null) => void;
  folders: MeetingFolder[];
  reloadFolders: () => void;
  onStarted: (status: MeetingStatus) => void;
  onOpen: (id: number, search?: string) => void;
}> = ({ folder, onFolder, folders, reloadFolders, onStarted, onOpen }) => {
  const { t } = useTranslation();
  const [search, setSearch] = useState("");
  const [query, setQuery] = useState<string | null>(null);
  const [tags, setTags] = useState<string[]>([]);
  const [tag, setTag] = useState<string | null>(null);
  const [meetings, setMeetings] = useState<MeetingSummary[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [state, setState] = useState<"loading" | "ready" | "failed">("loading");
  const request = useRef(0);
  const openFolder = folders.find((other) => other.id === folder);

  const load = useCallback(
    async (offset: number) => {
      const current = ++request.current;
      try {
        const page = ok(
          await commands.listMeetings(query, tag, folder, offset, PAGE_SIZE),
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
    [query, tag, folder],
  );

  // This page opens afresh after a meeting, which may have been moved, deleted
  // or tagged. Without its tags the list still works.
  useEffect(() => {
    reloadFolders();
  }, [reloadFolders]);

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

  const moved = (id: number, wanted: number | null) => {
    setMeetings((shown) =>
      shown
        .map((meeting) =>
          meeting.id === id ? { ...meeting, folder: wanted } : meeting,
        )
        .filter((meeting) => folder === null || meeting.folder === folder),
    );
    reloadFolders();
  };

  const exportAll = async () => {
    try {
      const count = ok(await commands.exportAllMeetings(folder));
      if (count !== null) toast.success(t("meetings.exportedAll", { count }));
    } catch (error) {
      toast.error(t("meetings.exportAllFailed", { error: errorText(error) }));
    }
  };

  return (
    <div className="flex flex-col gap-6 min-[940px]:flex-row-reverse min-[940px]:items-start">
      <StartCard folder={openFolder} onStarted={onStarted} />
      <div className="flex min-w-0 flex-1 flex-col gap-3">
        <div className="flex min-h-8 items-center justify-between gap-3">
          {openFolder ? (
            <FolderHeading
              key={openFolder.id}
              folder={openFolder}
              onClose={() => onFolder(null)}
              onChanged={reloadFolders}
            />
          ) : (
            <h3 className="font-display text-[18px] font-semibold leading-snug">
              {t("meetings.past")}
            </h3>
          )}
          {(meetings.length > 0 || query || tag) && (
            <Button
              onClick={exportAll}
              variant="secondary"
              size="sm"
              title={
                openFolder
                  ? t("meetings.folders.exportHint")
                  : t("meetings.exportAllHint")
              }
              className="flex shrink-0 items-center gap-2"
            >
              <Download className="h-4 w-4" aria-hidden="true" />
              <span>
                {openFolder
                  ? t("meetings.folders.export")
                  : t("meetings.exportAll")}
              </span>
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
        {folder === null &&
          !query &&
          (folders.length > 0 || meetings.length > 0) && (
            <FolderTiles
              folders={folders}
              onOpen={onFolder}
              onChanged={reloadFolders}
            />
          )}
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
            <>
              {meetings.length === 0 ? (
                <p className="sheet p-6 text-center text-sm text-ink-2">
                  {query || tag
                    ? t("meetings.noMatch")
                    : folder !== null
                      ? t("meetings.folders.empty")
                      : t("meetings.empty")}
                </p>
              ) : (
                <MeetingTimeline
                  meetings={meetings}
                  hasMore={hasMore}
                  folders={folders}
                  inFolder={folder}
                  onOpen={(id) => onOpen(id, query ?? undefined)}
                  onMoved={moved}
                />
              )}
              {hasMore && (
                <div className="text-center">
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => load(meetings.length)}
                  >
                    {t("meetings.showMore")}
                  </Button>
                </div>
              )}
            </>
          )
        )}
      </div>
    </div>
  );
};
