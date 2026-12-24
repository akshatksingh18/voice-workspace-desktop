import React, {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { readFile } from "@tauri-apps/plugin-fs";
import {
  Check,
  Copy,
  Download,
  AppWindow,
  FileAudio,
  FilePlus,
  FolderOpen,
  Pencil,
  RotateCcw,
  Search,
  Star,
  Trash2,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  commands,
  events,
  type HistoryEntry,
  type HistoryUpdatePayload,
} from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import {
  useTranscriptionJobsStore,
  type ActiveJobStatus,
} from "@/stores/transcriptionJobsStore";
import { formatDateTime, formatDay, formatTime } from "@/utils/dateFormat";
import { lightUp } from "@/lib/utils/lightUp";
import { targetTaken, useOpenTarget } from "@/stores/openTargetStore";
import { AudioPlayer, AudioPlayerGroup } from "../../ui/AudioPlayer";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { AppStyleDialog } from "./AppStyleDialog";
import { Input } from "../../ui/Input";
import { Textarea } from "../../ui/Textarea";
import { copyToClipboard } from "./clipboard";
import { historyDeliveryText } from "./deliveryText";
import { useSettings } from "@/hooks/useSettings";
import {
  normalizeCustomWord,
  parseCustomWords,
} from "../dictionary/customWords";
import { pickAndTranscribeFiles } from "./transcribeFiles";
import { suggestCustomWords, suggestReplacements } from "./learnFromEdit";
import type { WordReplacement } from "@/bindings";

const IconButton: React.FC<{
  onClick: () => void;
  title: string;
  disabled?: boolean;
  active?: boolean;
  children: React.ReactNode;
}> = ({ onClick, title, disabled, active, children }) => (
  <button
    onClick={onClick}
    disabled={disabled}
    className={`p-1.5 rounded-md flex items-center justify-center transition-colors cursor-pointer disabled:cursor-not-allowed disabled:text-text/20 ${
      active
        ? "text-logo-primary hover:text-logo-primary"
        : "text-ink-3 hover:text-logo-primary"
    }`}
    title={title}
  >
    {children}
  </button>
);

// A row's player and buttons wait until the pointer or the keyboard is on it,
// and stay while its recording plays.
const ON_HOVER =
  "opacity-0 transition-opacity group-hover/entry:opacity-100 group-focus-within/entry:opacity-100 group-has-[[data-playing]]/entry:opacity-100";

const PAGE_SIZE = 30;

// Wait this long after typing before searching.
const SEARCH_DELAY_MS = 250;
const SEARCH_BOX_ID = "history-search";
// A selection this short can be offered for Custom Words.
const MAX_PICKED_WORDS = 3;
const MAX_PICKED_LENGTH = 40;

/** Mirrors the backend search, for entries that arrive while searching. */
const matchesSearch = (entry: HistoryEntry, term: string) => {
  if (!term) return true;
  const needle = term.toLowerCase();
  return [
    entry.title,
    entry.transcription_text,
    entry.post_processed_text,
    entry.app_name,
  ]
    .filter((text): text is string => !!text)
    .some((text) => text.toLowerCase().includes(needle));
};

// Long text folds to this many lines until "Show more".
const FOLDED_LINES = 4;

interface HeaderButtonProps {
  onClick: () => void;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
  /** Tooltip when the label alone does not say enough. */
  hint?: string;
}

const HeaderButton: React.FC<HeaderButtonProps> = ({
  onClick,
  label,
  icon: Icon,
  hint,
}) => (
  <Button
    onClick={onClick}
    variant="ghost"
    size="sm"
    className="flex items-center gap-1.5 text-ink-2 hover:text-text"
    title={hint ?? label}
  >
    <Icon className="w-3.5 h-3.5" />
    <span>{label}</span>
  </Button>
);

export const HistorySettings: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { getSetting } = useSettings();
  const romanHinglish = getSetting("roman_hinglish_enabled") ?? false;
  const osType = useOsType();
  const jobs = useTranscriptionJobsStore((state) => state.jobs);
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [hasMore, setHasMore] = useState(true);
  const sentinelRef = useRef<HTMLDivElement>(null);
  const entriesRef = useRef<HistoryEntry[]>([]);
  const loadingRef = useRef(false);
  const [query, setQuery] = useState("");
  const [search, setSearch] = useState("");
  const searchRef = useRef("");
  const [savedOnly, setSavedOnly] = useState(false);
  const savedOnlyRef = useRef(false);
  // Bumped per first-page load, so a slow answer to an older search is dropped.
  const generationRef = useRef(0);

  useEffect(() => {
    const timer = setTimeout(() => setSearch(query.trim()), SEARCH_DELAY_MS);
    return () => clearTimeout(timer);
  }, [query]);

  // One opened from the search over everything: the list is searched for the
  // same words, and it is lit up once it is there.
  const target = useOpenTarget((state) => state.target);
  const wantedRef = useRef<{ id: number; search: string } | null>(null);
  useEffect(() => {
    if (target?.page !== "dictation") return;
    targetTaken();
    wantedRef.current = target;
    setQuery(target.search);
    setSearch(target.search);
    setSavedOnly(false);
  }, [target]);

  // Ctrl+F (Cmd+F on macOS) jumps to the search box.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        (e.ctrlKey || e.metaKey) &&
        !e.altKey &&
        e.key.toLowerCase() === "f"
      ) {
        const box = document.getElementById(SEARCH_BOX_ID);
        if (box instanceof HTMLInputElement) {
          e.preventDefault();
          box.focus();
          box.select();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Keep ref in sync for use in IntersectionObserver callback
  useEffect(() => {
    entriesRef.current = entries;
  }, [entries]);

  const loadPage = useCallback(async (cursor?: number) => {
    const isFirstPage = cursor === undefined;
    if (!isFirstPage && loadingRef.current) return;
    loadingRef.current = true;
    const generation = isFirstPage
      ? ++generationRef.current
      : generationRef.current;

    if (isFirstPage) setLoading(true);

    try {
      const result = await commands.getHistoryEntries(
        cursor ?? null,
        PAGE_SIZE,
        searchRef.current || null,
        savedOnlyRef.current,
      );
      if (generation !== generationRef.current) return;
      if (result.status === "ok") {
        const { entries: newEntries, has_more } = result.data;
        setEntries((prev) => {
          if (isFirstPage) return newEntries;
          const existingIds = new Set(prev.map((entry) => entry.id));
          return [
            ...prev,
            ...newEntries.filter((entry) => !existingIds.has(entry.id)),
          ];
        });
        setHasMore(has_more);
      }
    } catch (error) {
      console.error("Failed to load history entries:", error);
    } finally {
      if (generation === generationRef.current) {
        setLoading(false);
        loadingRef.current = false;
      }
    }
  }, []);

  // Initial load, and again whenever the search or the Saved filter changes
  useEffect(() => {
    searchRef.current = search;
    savedOnlyRef.current = savedOnly;
    loadPage();
  }, [loadPage, search, savedOnly]);

  // After the load above, so a list about to be replaced is not looked in.
  useEffect(() => {
    const wanted = wantedRef.current;
    if (!wanted || wanted.search !== search || loadingRef.current) return;
    const row = document.querySelector<HTMLElement>(
      `[data-entry="${wanted.id}"]`,
    );
    if (!row) return;
    wantedRef.current = null;
    lightUp(row);
  }, [target, search, entries, loading]);

  // Infinite scroll via IntersectionObserver
  useEffect(() => {
    if (loading) return;

    const sentinel = sentinelRef.current;
    if (!sentinel || !hasMore) return;

    const observer = new IntersectionObserver(
      (observerEntries) => {
        const first = observerEntries[0];
        if (first.isIntersecting) {
          const lastEntry = entriesRef.current[entriesRef.current.length - 1];
          if (lastEntry) {
            loadPage(lastEntry.id);
          }
        }
      },
      { threshold: 0 },
    );

    observer.observe(sentinel);
    return () => observer.disconnect();
  }, [loading, hasMore, loadPage]);

  // Listen for new entries added from the transcription pipeline
  useEffect(() => {
    const unlisten = events.historyUpdatePayload.listen((event) => {
      const payload: HistoryUpdatePayload = event.payload;
      if (payload.action === "added") {
        // New entries are never saved yet.
        if (savedOnlyRef.current) return;
        if (!matchesSearch(payload.entry, searchRef.current)) return;
        setEntries((prev) => [
          payload.entry,
          ...prev.filter((entry) => entry.id !== payload.entry.id),
        ]);
      } else if (payload.action === "updated") {
        setEntries((prev) =>
          prev.map((e) => (e.id === payload.entry.id ? payload.entry : e)),
        );
      }
      // "deleted" and "toggled" are handled by optimistic updates only,
      // so we intentionally ignore them here to avoid double-mutation.
    });

    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const toggleSaved = async (id: number) => {
    // Optimistic update
    setEntries((prev) =>
      prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
    );
    try {
      const result = await commands.toggleHistoryEntrySaved(id);
      if (result.status !== "ok") {
        // Revert on failure
        setEntries((prev) =>
          prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
        );
      }
    } catch (error) {
      console.error("Failed to toggle saved status:", error);
      // Revert on failure
      setEntries((prev) =>
        prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
      );
    }
  };

  const getAudioUrl = useCallback(
    async (fileName: string) => {
      try {
        const result = await commands.getAudioFilePath(fileName);
        if (result.status === "ok") {
          if (osType === "linux") {
            const fileData = await readFile(result.data);
            const blob = new Blob([fileData], { type: "audio/wav" });
            return URL.createObjectURL(blob);
          }
          return convertFileSrc(result.data, "asset");
        }
        return null;
      } catch (error) {
        console.error("Failed to get audio file path:", error);
        return null;
      }
    },
    [osType],
  );

  const deleteAudioEntry = async (id: number) => {
    // Optimistically remove
    setEntries((prev) => prev.filter((e) => e.id !== id));
    try {
      const result = await commands.deleteHistoryEntry(id);
      if (result.status !== "ok") {
        // Reload on failure
        loadPage();
      }
    } catch (error) {
      console.error("Failed to delete entry:", error);
      loadPage();
    }
  };

  const transcribeFile = async () => {
    try {
      await pickAndTranscribeFiles();
    } catch (error) {
      console.error("Failed to pick a file to transcribe:", error);
      toast.error(t("settings.history.transcribeFailed"));
    }
  };

  const openRecordingsFolder = async () => {
    try {
      const result = await commands.openRecordingsFolder();
      if (result.status !== "ok") {
        throw new Error(String(result.error));
      }
    } catch (error) {
      console.error("Failed to open recordings folder:", error);
    }
  };

  // "Delete shown": the count asked first, so the confirmation can name it.
  const [deleteCount, setDeleteCount] = useState<number | null>(null);
  const askDeleteShown = async () => {
    try {
      const result = await commands.countHistoryEntries(
        search.trim() || null,
        savedOnly,
      );
      if (result.status === "ok" && result.data > 0) {
        setDeleteCount(result.data);
      }
    } catch (error) {
      console.error("Failed to count history entries:", error);
    }
  };
  const deleteShown = async () => {
    const expected = deleteCount ?? 0;
    setDeleteCount(null);
    try {
      const result = await commands.deleteHistoryEntries(
        search.trim() || null,
        savedOnly,
        expected,
      );
      if (result.status !== "ok") {
        toast.error(t("settings.history.deleteShownError"));
      } else if (result.data === null) {
        toast.error(t("settings.history.deleteShownChanged"));
      } else {
        toast.success(
          t("settings.history.deletedShown", { count: result.data }),
        );
      }
    } catch {
      toast.error(t("settings.history.deleteShownError"));
    }
    loadPage();
  };

  // Writes what the page shows now (search and Saved filter) to a file.
  const exportHistory = async () => {
    try {
      const result = await commands.exportHistory(
        search.trim() || null,
        savedOnly,
        -new Date().getTimezoneOffset(),
      );
      if (result.status !== "ok") {
        toast.error(t("settings.history.exportError"));
      } else if (result.data === 0) {
        toast(t("settings.history.exportNothing"));
      } else if (result.data !== null) {
        toast.success(t("settings.history.exported", { count: result.data }));
      }
    } catch {
      toast.error(t("settings.history.exportError"));
    }
  };

  let content: React.ReactNode;

  // Neighbours from the same day, under one heading.
  const byDay = (list: HistoryEntry[]) => {
    const days: { day: string; entries: HistoryEntry[] }[] = [];
    for (const entry of list) {
      const day = formatDay(entry.timestamp * 1000, i18n.language);
      const last = days[days.length - 1];
      if (last?.day === day) last.entries.push(entry);
      else days.push({ day, entries: [entry] });
    }
    return days;
  };
  if (loading) {
    content = (
      <div className="sheet px-4 py-10 text-center text-sm text-ink-2">
        {t("settings.history.loading")}
      </div>
    );
  } else if (entries.length === 0) {
    content = (
      <div className="sheet px-4 py-10 text-center text-sm text-ink-2">
        {search
          ? t("settings.history.noMatches", { query: search })
          : savedOnly
            ? t("settings.history.noSaved")
            : t("settings.history.empty")}
      </div>
    );
  } else {
    content = (
      <>
        <AudioPlayerGroup>
          <div className="space-y-5">
            {byDay(entries).map(({ day, entries }) => (
              <section key={day}>
                <h3 className="sticky top-0 z-10 bg-background py-1.5 text-[13px] font-medium text-ink-2">
                  {day}
                </h3>
                <div className="sheet divide-y divide-line">
                  {entries.map((entry) => (
                    <HistoryEntryComponent
                      key={entry.id}
                      entry={entry}
                      job={jobs[entry.id]}
                      onToggleSaved={() => toggleSaved(entry.id)}
                      onCopyText={() => {
                        const text = historyDeliveryText(entry, romanHinglish);
                        return text === undefined
                          ? Promise.resolve(false)
                          : copyToClipboard(text);
                      }}
                      getAudioUrl={getAudioUrl}
                      deleteAudio={deleteAudioEntry}
                      retryTranscription={
                        commands.retryHistoryEntryTranscription
                      }
                      cancelTranscription={
                        commands.cancelHistoryEntryTranscription
                      }
                    />
                  ))}
                </div>
              </section>
            ))}
          </div>
        </AudioPlayerGroup>
        {/* Sentinel for infinite scroll */}
        <div ref={sentinelRef} className="h-1" />
      </>
    );
  }

  return (
    <div className="w-full">
      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          <h2 className="font-display text-[15px] font-semibold leading-snug">
            {t("settings.history.title")}
          </h2>
          <div className="-me-2.5 flex items-center">
            <HeaderButton
              onClick={transcribeFile}
              label={t("settings.history.transcribeFile")}
              icon={FilePlus}
            />
            <HeaderButton
              onClick={exportHistory}
              label={t("settings.history.export")}
              hint={t("settings.history.exportHint")}
              icon={Download}
            />
            <HeaderButton
              onClick={openRecordingsFolder}
              label={t("settings.history.openFolder")}
              icon={FolderOpen}
            />
          </div>
        </div>
        <div className="flex items-center gap-2">
          <label className="relative block flex-1">
            <span className="sr-only">{t("settings.history.searchLabel")}</span>
            <Search
              aria-hidden="true"
              className="w-4 h-4 absolute left-2.5 top-1/2 -translate-y-1/2 text-ink-3"
            />
            <Input
              id={SEARCH_BOX_ID}
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t("settings.history.searchPlaceholder")}
              title={t("settings.history.searchShortcut")}
              className="w-full pl-8"
              variant="compact"
            />
          </label>
          <Button
            onClick={() => setSavedOnly(!savedOnly)}
            variant={savedOnly ? "primary" : "secondary"}
            size="sm"
            className="flex items-center gap-1.5 shrink-0"
            aria-pressed={savedOnly}
          >
            <Star
              className="w-3.5 h-3.5"
              fill={savedOnly ? "currentColor" : "none"}
            />
            {t("settings.history.savedOnly")}
          </Button>
          <Button
            onClick={askDeleteShown}
            variant="danger-ghost"
            size="sm"
            className="flex items-center gap-1.5 shrink-0"
            disabled={entries.length === 0}
            title={t("settings.history.deleteShownHint")}
          >
            <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
            {t("settings.history.deleteShown")}
          </Button>
        </div>
        <Dialog
          open={deleteCount !== null}
          title={t("settings.history.deleteShownTitle", {
            count: deleteCount ?? 0,
          })}
          closeLabel={t("settings.history.close")}
          onOpenChange={(open) => {
            if (!open) setDeleteCount(null);
          }}
          footer={
            <>
              <Button variant="secondary" onClick={() => setDeleteCount(null)}>
                {t("settings.history.cancel")}
              </Button>
              <Button variant="danger" onClick={deleteShown}>
                {t("settings.history.deleteShownConfirm")}
              </Button>
            </>
          }
        >
          <p className="text-sm text-ink-2">
            {search.trim() || savedOnly
              ? t("settings.history.deleteShownBodyFiltered")
              : t("settings.history.deleteShownBody")}
          </p>
        </Dialog>
        {content}
      </div>
    </div>
  );
};

interface HistoryEntryProps {
  entry: HistoryEntry;
  job?: ActiveJobStatus;
  onToggleSaved: () => void;
  onCopyText: () => Promise<boolean>;
  getAudioUrl: (fileName: string) => Promise<string | null>;
  deleteAudio: (id: number) => Promise<void>;
  retryTranscription: (id: number) => Promise<void>;
  cancelTranscription: (id: number) => Promise<void>;
}

const HistoryEntryComponent: React.FC<HistoryEntryProps> = ({
  entry,
  job,
  onToggleSaved,
  onCopyText,
  getAudioUrl,
  deleteAudio,
  retryTranscription,
  cancelTranscription,
}) => {
  const { t, i18n } = useTranslation();
  const [showCopied, setShowCopied] = useState(false);
  const [showRaw, setShowRaw] = useState(false);
  const { getSetting, updateSetting, isUpdating } = useSettings();
  // Editing the text, and the Word Replacements a saved edit suggests.
  const [draft, setDraft] = useState<string | null>(null);
  const [savingEdit, setSavingEdit] = useState(false);
  const [suggestions, setSuggestions] = useState<WordReplacement[]>([]);
  // Names and terms the edit wrote, offered for Custom Words.
  const [wordSuggestions, setWordSuggestions] = useState<string[]>([]);
  // Words selected in the text, offered for Custom Words.
  const [picked, setPicked] = useState<string | null>(null);
  // The program whose Style kind is being set, from its label.
  const [styleApp, setStyleApp] = useState<string | null>(null);
  const deliveryText = historyDeliveryText(
    entry,
    getSetting("roman_hinglish_enabled") ?? false,
  );

  // Pressed cancel: a running job stops after its current chunk.
  const [cancelling, setCancelling] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [overflows, setOverflows] = useState(false);
  const textRef = useRef<HTMLParagraphElement>(null);

  // Queued or being transcribed in the background.
  const retrying = job !== undefined;
  useEffect(() => {
    if (!retrying) setCancelling(false);
  }, [retrying]);
  const hasTranscription = !!deliveryText?.trim();
  // What the app first wrote before Spoken Corrections or an edit, or else
  // the recognition before AI cleanup.
  const rawText = entry.uncorrected_text ?? entry.transcription_text;
  const folded = hasTranscription && !retrying && !expanded;

  // Offer "Show more" only when the folded text is actually cut off.
  useLayoutEffect(() => {
    const el = textRef.current;
    if (!el || !folded) return;
    const measure = () => setOverflows(el.scrollHeight > el.clientHeight + 1);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [folded, deliveryText]);

  const handleLoadAudio = useCallback(
    () => getAudioUrl(entry.file_name),
    [getAudioUrl, entry.file_name],
  );

  // The length, shown before the audio is loaded.
  const [recordingSeconds, setRecordingSeconds] = useState<number | null>(null);
  useEffect(() => {
    let current = true;
    commands
      .getRecordingDuration(entry.file_name)
      .then((result) => {
        if (current && result.status === "ok") setRecordingSeconds(result.data);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [entry.file_name]);

  const handleCopyText = async () => {
    if (!hasTranscription) {
      return;
    }

    const copied = await onCopyText();
    if (!copied) {
      toast.error(t("settings.history.copyError"));
      return;
    }

    setShowCopied(true);
    setTimeout(() => setShowCopied(false), 2000);
  };

  const startEdit = () => {
    setSuggestions([]);
    setDraft(deliveryText ?? "");
  };

  const saveEdit = async () => {
    if (draft === null || deliveryText === undefined) return;
    const before = deliveryText;
    const after = draft.trim();
    if (!after || after === before.trim()) {
      setDraft(null);
      return;
    }
    setSavingEdit(true);
    try {
      const result = await commands.editHistoryEntryText(entry.id, after);
      if (result.status !== "ok") throw new Error(String(result.error));
      setDraft(null);
      setSuggestions(
        suggestReplacements(
          before,
          after,
          getSetting("word_replacements") ?? [],
        ),
      );
      setWordSuggestions(
        suggestCustomWords(before, after, getSetting("custom_words") ?? []),
      );
    } catch (error) {
      console.error("Failed to edit entry:", error);
      toast.error(t("settings.history.editError"));
    } finally {
      setSavingEdit(false);
    }
  };

  // Put back what the app first wrote (undoing edits and Spoken Corrections),
  // or its text before Local Cleanup or AI cleanup. The cleaned text is kept
  // as the original, so the same button switches back.
  const restoreOriginal = async () => {
    if (!rawText?.trim()) return;
    setSavingEdit(true);
    try {
      const result = await commands.editHistoryEntryText(entry.id, rawText);
      if (result.status !== "ok") throw new Error(String(result.error));
      setShowRaw(false);
      setSuggestions([]);
      setWordSuggestions([]);
    } catch (error) {
      console.error("Failed to restore entry:", error);
      toast.error(t("settings.history.editError"));
    } finally {
      setSavingEdit(false);
    }
  };

  const pickSelection = () => {
    // Cleaned as the Custom Words box cleans what is typed, without the
    // punctuation a selection tends to catch at either end.
    const selected = normalizeCustomWord(
      window.getSelection()?.toString() ?? "",
    ).replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "");
    const words = selected.split(" ").filter(Boolean).length;
    setPicked(
      words >= 1 &&
        words <= MAX_PICKED_WORDS &&
        selected.length <= MAX_PICKED_LENGTH &&
        /\p{L}/u.test(selected)
        ? selected
        : null,
    );
  };

  const addPicked = () => {
    if (!picked) return;
    const existing = getSetting("custom_words") ?? [];
    // The same rules as the Custom Words box: a repeat in any case is skipped.
    const { words } = parseCustomWords(picked.replace(/[,;]/g, " "), existing);
    if (words.length === 0) {
      toast(t("settings.history.wordKnown", { word: picked }));
    } else {
      updateSetting("custom_words", [...existing, ...words]);
      toast.success(t("settings.history.wordAdded", { word: words[0] }));
    }
    setPicked(null);
    window.getSelection()?.removeAllRanges();
  };

  const learnWord = (word: string) => {
    const existing = getSetting("custom_words") ?? [];
    const { words } = parseCustomWords(word, existing);
    if (words.length === 0) {
      toast(t("settings.history.wordKnown", { word }));
    } else {
      updateSetting("custom_words", [...existing, ...words]);
      toast.success(t("settings.history.wordAdded", { word: words[0] }));
    }
    setWordSuggestions((prev) => prev.filter((other) => other !== word));
  };

  const learn = (rule: WordReplacement) => {
    const rules = getSetting("word_replacements") ?? [];
    if (
      !rules.some((old) => old.from.toLowerCase() === rule.from.toLowerCase())
    ) {
      updateSetting("word_replacements", [...rules, rule]);
    }
    setSuggestions((prev) => prev.filter((other) => other !== rule));
    toast.success(t("settings.history.learned", rule));
  };

  const handleDeleteEntry = async () => {
    try {
      await deleteAudio(entry.id);
    } catch (error) {
      console.error("Failed to delete entry:", error);
      toast.error(t("settings.history.deleteError"));
    }
  };

  const formattedDate = formatDateTime(String(entry.timestamp), i18n.language);

  let progressText = t("settings.history.transcribing");
  if (job?.state === "queued") {
    progressText = t("settings.history.waiting");
  } else if (job?.state === "running" && job.percent > 0) {
    progressText = t("settings.history.transcribingPercent", {
      percent: job.percent,
    });
  }

  return (
    <div
      data-entry={entry.id}
      className="group/entry relative grid grid-cols-[4.75rem_minmax(0,1fr)] gap-x-3 px-4 pb-3.5 pt-2.5"
    >
      <p
        className="pt-1 text-[13px] leading-6 text-ink-2"
        title={formattedDate}
      >
        {formatTime(entry.timestamp * 1000, i18n.language)}
        {/* Its button says it too, once the row is pointed at. */}
        {entry.saved && (
          <Star
            className="block size-3.5 text-logo-primary"
            fill="currentColor"
            aria-hidden="true"
          />
        )}
      </p>
      <div className="flex min-w-0 flex-col gap-2">
        {draft !== null ? (
          <div className="flex flex-col gap-2">
            <Textarea
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") setDraft(null);
                if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) saveEdit();
              }}
              aria-label={t("settings.history.editLabel")}
              variant="compact"
              className="w-full font-normal"
              autoFocus
            />
            <div className="flex items-center gap-2">
              <Button
                onClick={saveEdit}
                disabled={savingEdit || !draft.trim()}
                variant="primary"
                size="sm"
              >
                {t("settings.history.saveEdit")}
              </Button>
              <Button
                onClick={() => setDraft(null)}
                variant="secondary"
                size="sm"
              >
                {t("settings.history.cancelEdit")}
              </Button>
              <span className="text-xs text-ink-3">
                {t("settings.history.editHint")}
              </span>
            </div>
          </div>
        ) : (
          <div className="flex flex-col items-start gap-1 pt-1">
            <p
              ref={textRef}
              onMouseUp={hasTranscription ? pickSelection : undefined}
              onKeyUp={hasTranscription ? pickSelection : undefined}
              className={`w-full text-[15px] leading-6 ${
                retrying
                  ? ""
                  : hasTranscription
                    ? "text-text select-text cursor-text whitespace-pre-wrap break-words"
                    : "text-ink-3"
              }`}
              style={
                retrying
                  ? { animation: "transcribe-pulse 3s ease-in-out infinite" }
                  : folded
                    ? {
                        display: "-webkit-box",
                        WebkitLineClamp: FOLDED_LINES,
                        WebkitBoxOrient: "vertical",
                        overflow: "hidden",
                      }
                    : undefined
              }
            >
              {retrying && (
                <style>{`
            @keyframes transcribe-pulse {
              0%, 100% { color: var(--color-ink-3); }
              50% { color: var(--color-text); }
            }
          `}</style>
              )}
              {retrying
                ? progressText
                : hasTranscription
                  ? deliveryText
                  : deliveryText === undefined
                    ? t("settings.voiceWorkspace.retryRomanHistory")
                    : entry.source_name
                      ? // Cancelled, interrupted by a quit, or failed.
                        t("settings.history.notTranscribed")
                      : t("settings.history.transcriptionFailed")}
            </p>
            {hasTranscription && !retrying && (expanded || overflows) && (
              <button
                type="button"
                onClick={() => setExpanded(!expanded)}
                className="text-xs font-medium text-ink-3 hover:text-logo-primary cursor-pointer"
              >
                {expanded
                  ? t("settings.history.showLess")
                  : t("settings.history.showMore")}
              </button>
            )}
          </div>
        )}

        {picked && (
          <div className="flex items-center gap-2">
            <Button
              onClick={addPicked}
              disabled={isUpdating("custom_words")}
              variant="secondary"
              size="sm"
            >
              {t("settings.history.addWord", { word: picked })}
            </Button>
            <button
              type="button"
              onClick={() => setPicked(null)}
              className="text-xs text-ink-3 hover:text-logo-primary cursor-pointer"
            >
              {t("settings.history.notNow")}
            </button>
          </div>
        )}

        {(suggestions.length > 0 || wordSuggestions.length > 0) && (
          <div
            className="rounded-md border border-line px-3 py-2 space-y-2"
            role="status"
          >
            <p className="text-xs text-ink-2">
              {t("settings.history.learnPrompt")}
            </p>
            <div className="flex flex-wrap items-center gap-2">
              {suggestions.map((rule) => (
                <Button
                  key={rule.from}
                  onClick={() => learn(rule)}
                  disabled={isUpdating("word_replacements")}
                  variant="secondary"
                  size="sm"
                >
                  {t("settings.history.learnRule", rule)}
                </Button>
              ))}
              {wordSuggestions.map((word) => (
                <Button
                  key={`word:${word}`}
                  onClick={() => learnWord(word)}
                  disabled={isUpdating("custom_words")}
                  variant="secondary"
                  size="sm"
                >
                  {t("settings.history.addWord", { word })}
                </Button>
              ))}
              <button
                type="button"
                onClick={() => {
                  setSuggestions([]);
                  setWordSuggestions([]);
                }}
                className="text-xs text-ink-3 hover:text-logo-primary cursor-pointer"
              >
                {t("settings.history.notNow")}
              </button>
            </div>
          </div>
        )}

        {rawText && rawText !== deliveryText && (
          <div>
            <button
              type="button"
              className="cursor-pointer text-[13px] text-ink-2 underline decoration-line-strong underline-offset-2 hover:text-text"
              onClick={() => setShowRaw(!showRaw)}
            >
              {t(
                entry.uncorrected_text
                  ? showRaw
                    ? "settings.history.hideUncorrected"
                    : "settings.history.showUncorrected"
                  : showRaw
                    ? "settings.voiceWorkspace.hideRaw"
                    : "settings.voiceWorkspace.showRaw",
              )}
            </button>
            {showRaw && (
              <>
                <p className="text-sm whitespace-pre-wrap select-text">
                  {rawText}
                </p>
                {!retrying && deliveryText !== undefined && (
                  <button
                    type="button"
                    onClick={restoreOriginal}
                    disabled={savingEdit}
                    className="mt-1 text-xs font-medium text-ink-3 hover:text-logo-primary cursor-pointer disabled:cursor-not-allowed"
                  >
                    {t("settings.history.restoreOriginal")}
                  </button>
                )}
              </>
            )}
          </div>
        )}

        <div className="flex min-w-0 max-w-full items-center gap-3 empty:hidden">
          {entry.source_name && (
            <span
              className="flex items-center gap-1 min-w-0 text-[13px] text-ink-2"
              title={entry.source_name}
            >
              <FileAudio width={14} height={14} className="shrink-0" />
              <span className="truncate">{entry.source_name}</span>
            </span>
          )}
          {entry.app_name && (
            <button
              type="button"
              className="flex items-center gap-1 min-w-0 rounded text-[13px] text-ink-2 hover:text-text hover:underline"
              title={t("settings.history.pastedInto", {
                app: entry.app_name,
              })}
              aria-label={t("settings.history.appStyle.open", {
                app: entry.app_name,
              })}
              onClick={() => setStyleApp(entry.app_name)}
            >
              <AppWindow
                width={14}
                height={14}
                className="shrink-0"
                aria-hidden="true"
              />
              <span className="truncate">{entry.app_name}</span>
            </button>
          )}
          {styleApp !== null && (
            <AppStyleDialog
              appName={styleApp}
              onClose={() => setStyleApp(null)}
            />
          )}
        </div>
        <div
          className={`absolute -top-3.5 end-3 z-20 flex max-w-[calc(100%-1.5rem)] items-center gap-2 rounded-full border border-line bg-background py-0.5 pe-1.5 ps-3 shadow-sm ${ON_HOVER}`}
        >
          <AudioPlayer
            onLoadRequest={handleLoadAudio}
            knownDuration={recordingSeconds}
            className="w-44 min-w-0"
          />
          <div className="flex shrink-0 items-center">
            <IconButton
              onClick={handleCopyText}
              disabled={!hasTranscription || retrying}
              title={t("settings.history.copyToClipboard")}
            >
              {showCopied ? (
                <Check width={16} height={16} />
              ) : (
                <Copy width={16} height={16} />
              )}
            </IconButton>
            <IconButton
              onClick={startEdit}
              disabled={!hasTranscription || retrying || draft !== null}
              title={t("settings.history.edit")}
            >
              <Pencil width={16} height={16} />
            </IconButton>
            <IconButton
              onClick={onToggleSaved}
              active={entry.saved}
              title={
                entry.saved
                  ? t("settings.history.unsave")
                  : t("settings.history.save")
              }
            >
              <Star
                width={16}
                height={16}
                fill={entry.saved ? "currentColor" : "none"}
              />
            </IconButton>
            {retrying ? (
              <IconButton
                onClick={() => {
                  setCancelling(true);
                  void cancelTranscription(entry.id);
                }}
                disabled={cancelling}
                title={t("settings.history.cancelTranscription")}
              >
                <X width={16} height={16} />
              </IconButton>
            ) : (
              <IconButton
                onClick={() => retryTranscription(entry.id)}
                title={t("settings.history.retranscribe")}
              >
                <RotateCcw width={16} height={16} />
              </IconButton>
            )}
            <IconButton
              onClick={handleDeleteEntry}
              title={t("settings.history.delete")}
            >
              <Trash2 width={16} height={16} />
            </IconButton>
          </div>
        </div>
      </div>
    </div>
  );
};
