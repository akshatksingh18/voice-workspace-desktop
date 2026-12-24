/** Start a meeting, or open a past one. */
import React, { useCallback, useEffect, useId, useRef, useState } from "react";
import {
  CalendarDays,
  Download,
  FileAudio,
  Folder,
  ListChecks,
  Mic,
  MonitorSpeaker,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  commands,
  type MeetingFolder,
  type MeetingStatus,
  type MeetingSummary,
  type MeetingTitle,
} from "@/bindings";
import { pickMediaFile } from "../settings/history/transcribeFiles";
import { Alert } from "../ui/Alert";
import { Button } from "../ui/Button";
import { formatDay } from "@/utils/dateFormat";
import { errorText, ok } from "../notes/noteBackend";
import { Chip } from "../notes/TagField";
import { IconButton } from "../notes/IconButton";
import { NO_FOLDER } from "./FolderMenu";
import { FolderHeading, FolderTiles, LooseHeading } from "./MeetingFolders";
import { MeetingPicks } from "./MeetingPicks";
import { MeetingTimeline } from "./MeetingTimeline";
import { dayAfter } from "./meetingTranscript";
import { useMeetingUndo } from "./meetingUndo";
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
  folders: MeetingFolder[];
  onStarted: (status: MeetingStatus) => void;
}> = ({ folder, folders, onStarted }) => {
  const { t } = useTranslation();
  const titlesId = useId();
  const [title, setTitle] = useState("");
  const [titles, setTitles] = useState<MeetingTitle[]>([]);
  // The folder an earlier meeting of this name suggested and was refused.
  const [refused, setRefused] = useState<number | null>(null);
  const [microphone, setMicrophone] = useState(true);
  const [systemAudio, setSystemAudio] = useState(true);
  const [starting, setStarting] = useState(false);
  const [reading, setReading] = useState(false);
  const busy = starting || reading;

  // Without them nothing is suggested. The folders are read again after every
  // move and deletion, which can change where a title goes.
  useEffect(() => {
    let open = true;
    commands.listMeetingTitles().then((found) => {
      if (open && found.status === "ok") setTitles(found.data);
    });
    return () => {
      open = false;
    };
  }, [folders]);

  // A meeting that comes round again goes where the last one of its name is.
  const name = title.trim().replace(/\s+/g, " ").toLowerCase();
  const known = titles.find((other) => other.title.toLowerCase() === name);
  const suggested = folder
    ? undefined
    : folders.find(
        (other) => other.id === known?.folder && other.id !== refused,
      );
  const goesInto = folder ?? suggested;

  // The meeting runs either way; only its folder can fail here.
  const file = async (id: number, into?: MeetingFolder) => {
    if (!into) return;
    const filed = await commands.fileMeetings([id], into.id);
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
      await file(meeting.id, goesInto);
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
        // Its title is the name of the file, not the one typed.
        await file(status.meeting.id, folder);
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
        list={titlesId}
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
      <datalist id={titlesId}>
        {titles.map((other) => (
          <option key={other.title} value={other.title} />
        ))}
      </datalist>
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
      {goesInto && (
        <div className="flex min-w-0 items-center gap-1.5 text-[13px] text-ink-2">
          <Folder className="h-4 w-4 shrink-0" aria-hidden="true" />
          <span className="truncate">
            {t("meetings.folders.goesIn", { name: goesInto.name })}
          </span>
          {suggested && (
            <IconButton
              label={t("meetings.folders.notThisTime")}
              onClick={() => setRefused(suggested.id)}
            >
              <X className="h-3.5 w-3.5" aria-hidden="true" />
            </IconButton>
          )}
        </div>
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
  /** How many meetings are in no folder. */
  loose: number;
  /** How many are in the trash. */
  trashed: number;
  reloadFolders: () => void;
  onStarted: (status: MeetingStatus) => void;
  onOpen: (id: number, search?: string) => void;
  onTrash: () => void;
}> = ({
  folder,
  onFolder,
  folders,
  loose,
  trashed,
  reloadFolders,
  onStarted,
  onOpen,
  onTrash,
}) => {
  const { t, i18n } = useTranslation();
  const undone = useMeetingUndo((state) => state.undone);
  const [search, setSearch] = useState("");
  const [query, setQuery] = useState<string | null>(null);
  const [tags, setTags] = useState<string[]>([]);
  const [tag, setTag] = useState<string | null>(null);
  // The day the list starts at, going back, and the start of the one after.
  const [day, setDay] = useState("");
  const before = dayAfter(day);
  const dayField = useRef<HTMLInputElement>(null);
  const [meetings, setMeetings] = useState<MeetingSummary[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [state, setState] = useState<"loading" | "ready" | "failed">("loading");
  const [picked, setPicked] = useState<ReadonlySet<number> | null>(null);
  const request = useRef(0);
  const openFolder = folders.find((other) => other.id === folder);

  const load = useCallback(
    async (offset: number) => {
      const current = ++request.current;
      try {
        const page = ok(
          await commands.listMeetings(
            query,
            tag,
            folder,
            before,
            offset,
            PAGE_SIZE,
          ),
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
    [query, tag, folder, before],
  );

  // This page opens afresh after a meeting, which may have been moved, deleted
  // or tagged. Without its tags the list still works.
  useEffect(() => {
    reloadFolders();
  }, [reloadFolders, undone]);

  useEffect(() => {
    let open = true;
    commands.listMeetingTags().then((found) => {
      if (open && found.status === "ok") setTags(found.data);
    });
    return () => {
      open = false;
    };
  }, [undone]);

  useEffect(() => {
    load(0);
    return () => {
      request.current++;
    };
  }, [load, undone]);

  useEffect(() => {
    const wanted = search.trim() || null;
    if (wanted === query) return;
    const timer = setTimeout(() => setQuery(wanted), SEARCH_DELAY_MS);
    return () => clearTimeout(timer);
  }, [search, query]);

  const goTo = (wanted: number | null) => {
    setPicked(null);
    onFolder(wanted);
  };

  const moved = (ids: number[], wanted: number | null) => {
    setMeetings((shown) =>
      shown
        .map((meeting) =>
          ids.includes(meeting.id) ? { ...meeting, folder: wanted } : meeting,
        )
        .filter(
          (meeting) =>
            folder === null || (meeting.folder ?? NO_FOLDER) === folder,
        ),
    );
    setPicked(null);
    reloadFolders();
  };

  const deleted = (ids: number[]) => {
    setMeetings((shown) =>
      shown.filter((meeting) => !ids.includes(meeting.id)),
    );
    setPicked(null);
    reloadFolders();
  };

  const pick = (id: number) =>
    setPicked((before) => {
      const next = new Set(before);
      if (!next.delete(id)) next.add(id);
      return next;
    });

  const exportAll = async () => {
    try {
      const count = ok(await commands.exportAllMeetings(folder, null));
      if (count !== null) toast.success(t("meetings.exportedAll", { count }));
    } catch (error) {
      toast.error(t("meetings.exportAllFailed", { error: errorText(error) }));
    }
  };

  return (
    <div className="flex flex-col gap-6 min-[940px]:flex-row-reverse min-[940px]:items-start">
      <StartCard folder={openFolder} folders={folders} onStarted={onStarted} />
      <div className="flex min-w-0 flex-1 flex-col gap-3">
        <div className="flex min-h-8 flex-wrap items-center justify-between gap-x-3 gap-y-2">
          {openFolder ? (
            <FolderHeading
              key={openFolder.id}
              folder={openFolder}
              onClose={() => goTo(null)}
              onChanged={reloadFolders}
            />
          ) : folder === NO_FOLDER ? (
            <LooseHeading onClose={() => goTo(null)} />
          ) : (
            <h3 className="font-display text-[18px] font-semibold leading-snug">
              {t("meetings.past")}
            </h3>
          )}
          {(meetings.length > 0 || query || tag || before) && (
            <div className="flex shrink-0 items-center gap-2">
              {!picked && meetings.length > 0 && (
                <Button
                  onClick={() => setPicked(new Set())}
                  variant="secondary"
                  size="sm"
                  title={t("meetings.select.startHint")}
                  className="flex items-center gap-2"
                >
                  <ListChecks className="h-4 w-4" aria-hidden="true" />
                  <span>{t("meetings.select.start")}</span>
                </Button>
              )}
              <Button
                onClick={exportAll}
                variant="secondary"
                size="sm"
                title={
                  openFolder
                    ? t("meetings.folders.exportHint")
                    : folder === NO_FOLDER
                      ? t("meetings.folders.exportNoneHint")
                      : t("meetings.exportAllHint")
                }
                className="flex items-center gap-2"
              >
                <Download className="h-4 w-4" aria-hidden="true" />
                <span>
                  {openFolder
                    ? t("meetings.folders.export")
                    : folder === NO_FOLDER
                      ? t("meetings.folders.exportNone")
                      : t("meetings.exportAll")}
                </span>
              </Button>
            </div>
          )}
        </div>
        <div className="flex items-center gap-1.5">
          <input
            type="search"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t("meetings.search")}
            aria-label={t("meetings.search")}
            className="min-w-0 flex-1 rounded-lg border border-line-strong bg-background px-3 py-1.5 text-sm focus:border-logo-primary focus:outline-none"
          />
          <div className="relative">
            <IconButton
              label={t("meetings.day.choose")}
              onClick={() => dayField.current?.showPicker()}
            >
              <CalendarDays className="h-[18px] w-[18px]" aria-hidden="true" />
            </IconButton>
            {/* Only its calendar is used, opened by the button over it. */}
            <input
              ref={dayField}
              type="date"
              tabIndex={-1}
              aria-hidden="true"
              value={day}
              max="9999-12-31"
              onChange={(event) => setDay(event.target.value)}
              className="pointer-events-none absolute inset-0 -z-10 h-full w-full opacity-0"
            />
          </div>
        </div>
        {before !== null && (
          <div>
            <button
              type="button"
              title={t("meetings.day.clear")}
              onClick={() => setDay("")}
              className="flex cursor-pointer items-center gap-1.5 rounded-md border border-line-strong bg-wash px-2 py-0.5 text-[13px] text-ink-2 transition-colors hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
            >
              <span>
                {t("meetings.day.upTo", {
                  day: formatDay(before - 1, i18n.language),
                })}
              </span>
              <X className="h-3.5 w-3.5" aria-hidden="true" />
            </button>
          </div>
        )}
        {folder === null &&
          !query &&
          !picked &&
          before === null &&
          (folders.length > 0 || meetings.length > 0 || trashed > 0) && (
            <FolderTiles
              folders={folders}
              loose={loose}
              trashed={trashed}
              onOpen={goTo}
              onTrash={onTrash}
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
        {picked && (
          <MeetingPicks
            // One that a search or a tag has hidden is left alone.
            meetings={meetings.filter((meeting) => picked.has(meeting.id))}
            folders={folders}
            onAll={
              meetings.every((meeting) => picked.has(meeting.id))
                ? undefined
                : () => setPicked(new Set(meetings.map(({ id }) => id)))
            }
            onMoved={moved}
            onDeleted={deleted}
            onDone={() => setPicked(null)}
          />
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
                  {query || tag || before
                    ? t("meetings.noMatch")
                    : folder === NO_FOLDER
                      ? t("meetings.folders.noneEmpty")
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
                  picked={picked}
                  onOpen={(id) =>
                    picked ? pick(id) : onOpen(id, query ?? undefined)
                  }
                  onMoved={(id, wanted) => moved([id], wanted)}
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
