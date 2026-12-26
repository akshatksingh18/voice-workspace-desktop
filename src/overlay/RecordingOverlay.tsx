import { listen } from "@tauri-apps/api/event";
import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import "./RecordingOverlay.css";
import { commands, events } from "@/bindings";
import type {
  StreamPhase,
  StreamPhaseEvent,
  StreamTextEvent,
  StreamWorkKind,
} from "@/bindings";
import i18n, { syncLanguageFromSettings } from "@/i18n";
import type { ModelStateEvent } from "@/lib/types/events";
import { getLanguageDirection } from "@/lib/utils/rtl";
import { RestingBar } from "./RestingBar";
import { ReviewCard } from "./ReviewCard";
import { TimeUpCard } from "./TimeUpCard";
import {
  formatLength,
  formatNow,
  formatShortDate,
  formatWhen,
} from "@/utils/dateFormat";
import { SILENCE_WARN_MS, hasSound } from "./silence";
import { wordDiff } from "./wordDiff";

/** Short notices, mostly failures; they hide themselves. */
const NOTICE_KEYS = {
  "paste-failed": "overlay.pasteFailed",
  "mic-blocked": "overlay.micBlocked",
  "mic-missing": "overlay.micMissing",
  "recording-failed": "overlay.recordingFailed",
  "transcription-failed": "overlay.transcriptionFailed",
  "note-failed": "overlay.noteFailed",
  "note-added": "overlay.noteAdded",
  "nothing-selected": "overlay.nothingSelected",
  "edit-unavailable": "overlay.editUnavailable",
  "edit-failed": "overlay.editFailed",
  "selection-too-long": "overlay.selectionTooLong",
  "admin-window": "overlay.adminWindow",
  "word-added": "overlay.wordAdded",
  "word-known": "overlay.wordKnown",
  "not-a-word": "overlay.notAWord",
  "nothing-to-fix": "overlay.nothingToFix",
  "sound-lost": "overlay.soundLost",
  "moment-marked": "overlay.momentMarked",
  "nothing-to-mark": "overlay.nothingToMark",
  "meeting-quiet": "overlay.meetingQuiet",
  "last-changed": "overlay.lastChanged",
  cancelled: "overlay.cancelled",
} as const;
type NoticeState = keyof typeof NOTICE_KEYS;
const isNotice = (state: string): state is NoticeState => state in NOTICE_KEYS;

type OverlayState =
  | "recording"
  | "streaming"
  | "transcribing"
  | "processing"
  | "voice-edit"
  | "resting"
  | "review"
  | "command"
  | "command-choice"
  | "time-up"
  | "reminder-up"
  | NoticeState;

/** An app, or a file with where it is and when it last changed. */
type Choice = { name: string; folder?: string; changed?: number };

/** How a spoken command went (`voice_command/run.rs`). */
type CommandReport = {
  kind: string;
  percent?: number;
  heard?: string;
  name?: string;
  apps?: Choice[];
  files?: Choice[];
  length_ms?: number | null;
  left_ms?: number;
  count?: number;
  /** Unix milliseconds. */
  at_ms?: number;
  list?: string;
  player?: string;
};
/** Shown with a grey mark instead of a tick. */
const COMMAND_MARKS: Record<string, string> = {
  "not-understood": "?",
  "no-app": "?",
  "nothing-called": "?",
  "no-file": "?",
  "no-timer": "?",
  "no-reminder": "?",
  "no-alarm": "?",
  "needs-time": "?",
  "no-site": "?",
  "no-item": "?",
  "which-item": "?",
  "no-list": "?",
  listening: "…",
  opening: "…",
  "opening-file": "…",
  "opening-site": "…",
  "searching-song": "…",
};
const COMMAND_FAILURES = [
  "volume-failed",
  "nothing-playing",
  "cannot-skip",
  "no-answer",
  "started",
  "not-opened",
  "stays-behind",
  "not-running",
  "too-many-timers",
  "time-passed",
  "list-failed",
  "no-screen-model",
];

/** The voice edit's preview: what was said, and the text before and after. */
type EditCheck =
  | { kind: "numbers"; lost: string[]; added: string[] }
  | { kind: "names"; lost: string[] }
  | { kind: "negation" };
type EditPreview = {
  instruction: string;
  before: string;
  after: string;
  /** What the answer changed that the instruction did not ask for. */
  checks?: EditCheck[];
};

// The paste shortcut named in the "not pasted" notice.
const PASTE_KEYS = /mac/i.test(navigator.userAgent) ? "⌘V" : "Ctrl+V";

// The level trace: one tick per moment, the newest at the end, so a pause shows
// as a flat stretch. The small bar shows the last 24 or so, the open one all.
const TRACE_TICKS = 72;
const TRACE_EVERY_MS = 80;
const NO_TRACE: number[] = Array(TRACE_TICKS).fill(0);

// Only call out a model load in the Live preview once it has run this long.
// Warm loads finish in well under this (~0.2s on Apple Silicon, ~1.5s on a
// Windows CPU backend), so the common case never flashes a loading notice while
// the user is speaking; cold loads can take 40s+.
const SLOW_MODEL_LOAD_MS = 2000;

const RecordingOverlay: React.FC = () => {
  const { t } = useTranslation();
  const [isVisible, setIsVisible] = useState(false);
  const [state, setState] = useState<OverlayState>("recording");
  // `Stream::play()` returning does not mean hardware callbacks are flowing.
  // Stay visually in an arming state until the backend processes the first
  // actual microphone sample chunk.
  const [captureReady, setCaptureReady] = useState(false);
  // Recording starts while the model loads in the background. Say so, otherwise
  // a cold start looks like an empty Live preview that ignores speech, then a
  // hung "Transcribing..." spinner. Once recording stops, any in-flight load is
  // the wait, so the working label reflects it immediately; the Live notice
  // waits for the load to be slow so fast loads don't flash it mid-speech.
  const [modelLoading, setModelLoading] = useState(false);
  const [modelLoadSlow, setModelLoadSlow] = useState(false);
  const modelLoadTimerRef = useRef<ReturnType<typeof setTimeout>>();
  // Latched per Live session: once the loading notice has opened the panel, keep
  // it open after the load so it doesn't collapse and reopen when text arrives.
  const [loadNoticeShown, setLoadNoticeShown] = useState(false);
  const [trace, setTrace] = useState<number[]>(NO_TRACE);
  const [streamText, setStreamText] = useState<StreamTextEvent>({
    committed: "",
    tentative: "",
  });
  const [phase, setPhase] = useState<StreamPhase>("listening");
  const [workKind, setWorkKind] = useState<StreamWorkKind>("transcribing");
  const [elapsed, setElapsed] = useState(0);
  // Bumped on each new streaming session so the Live card remounts fresh (replays
  // the pop-in, and never animates in from the previous panel's open size).
  const [session, setSession] = useState(0);
  // Overlay placement (top vs bottom of the screen). The Live panel grows downward
  // from a top overlay (oldest line under the pill) and upward from a bottom one.
  const [position, setPosition] = useState<"top" | "bottom">("bottom");
  // True once live text overflows the cap. A top overlay fades its top edge only
  // while overflowing, so the resting first line stays crisp flush under the pill.
  const [overflowing, setOverflowing] = useState(false);
  // The dictation shortcut, for the resting bar's hint.
  const [dictateKeys, setDictateKeys] = useState("");
  // The chosen microphone, for the resting bar's menu.
  const [microphone, setMicrophone] = useState("default");
  const [reviewText, setReviewText] = useState("");
  const [editPreview, setEditPreview] = useState<EditPreview | null>(null);
  const [commandReport, setCommandReport] = useState<CommandReport | null>(
    null,
  );

  // The loudest level since the last tick, and when that tick was drawn.
  const tickRef = useRef({ level: 0, at: 0 });
  // Whether any sound has arrived since capture began, and whether the
  // microphone has stayed silent long enough to say so.
  const heardRef = useRef(false);
  const silenceTimerRef = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [silent, setSilent] = useState(false);
  // Counts what the bar was told to show; only the newest counts.
  const turnRef = useRef(0);
  // Live-text scroll-back: the text region "sticks" to the newest line while the
  // user is at the bottom; if they scroll up to read history, auto-follow pauses
  // until they scroll back down.
  const capRef = useRef<HTMLDivElement>(null);
  const pinnedRef = useRef(true);
  const direction = getLanguageDirection(i18n.language);

  useEffect(() => {
    const setupEventListeners = async () => {
      const unlistenShow = await listen("show-overlay", async (event) => {
        const overlayState = event.payload as OverlayState;
        const turn = ++turnRef.current;
        // Reset synchronously before settings I/O. A fast microphone can emit
        // recording-ready while the awaits below are in flight; resetting after
        // them would overwrite that event and leave the overlay stuck arming.
        if (overlayState === "recording" || overlayState === "streaming") {
          clearTimeout(silenceTimerRef.current);
          heardRef.current = false;
          setSilent(false);
          setCaptureReady(false);
          setElapsed(0);
          tickRef.current = { level: 0, at: 0 };
          setTrace(NO_TRACE);
          setStreamText({ committed: "", tentative: "" });
        }

        await syncLanguageFromSettings();
        // The Live panel flows downward from a top overlay and upward from a
        // bottom one; read the placement so the layout can flip to match.
        try {
          const settings = await commands.getAppSettings();
          if (settings.status === "ok") {
            setPosition(
              settings.data.overlay_position === "top" ? "top" : "bottom",
            );
            setDictateKeys(
              settings.data.bindings?.transcribe?.current_binding ?? "",
            );
            setMicrophone(settings.data.selected_microphone ?? "default");
          }
        } catch {
          // Keep the previous/default placement if settings can't be read.
        }
        // Something newer was shown, or the bar put away, in the meantime.
        if (turnRef.current !== turn) return;
        setState(overlayState);
        if (overlayState === "streaming") {
          setPhase("listening");
          setWorkKind("transcribing");
          setLoadNoticeShown(false);
        }
        // Remount the Live card, or the resting pill, fresh each time.
        setSession((s) => s + 1);
        setIsVisible(true);
      });

      const unlistenHide = await listen("hide-overlay", () => {
        turnRef.current += 1;
        clearTimeout(silenceTimerRef.current);
        setSilent(false);
        setIsVisible(false);
        setCaptureReady(false);
      });

      // Sent just before the overlay shows the "voice-edit" state.
      const unlistenEdit = await listen<EditPreview>(
        "voice-edit-preview",
        (event) => setEditPreview(event.payload),
      );

      // Sent just before the overlay shows the "review" state.
      const unlistenReview = await listen<string>("review-text", (event) =>
        setReviewText(event.payload),
      );

      // Sent just before the overlay shows the "command" state.
      const unlistenCommand = await listen<CommandReport>(
        "command-report",
        (event) => setCommandReport(event.payload),
      );

      const unlistenReady = await listen("recording-ready", () => {
        setElapsed(0);
        setCaptureReady(true);
        clearTimeout(silenceTimerRef.current);
        silenceTimerRef.current = setTimeout(() => {
          if (!heardRef.current) setSilent(true);
        }, SILENCE_WARN_MS);
      });

      const unlistenLevel = await listen<number[]>("mic-level", (event) => {
        const newLevels = event.payload as number[];
        if (!heardRef.current && hasSound(newLevels)) {
          heardRef.current = true;
          clearTimeout(silenceTimerRef.current);
          setSilent(false);
        }
        const tick = tickRef.current;
        tick.level = Math.max(tick.level, ...newLevels);
        const now = performance.now();
        if (now - tick.at < TRACE_EVERY_MS) return;
        const level = tick.level;
        tickRef.current = { level: 0, at: now };
        setTrace((shown) => [...shown.slice(1), level]);
      });

      const unlistenStream = await events.streamTextEvent.listen((event) => {
        setStreamText(event.payload);
      });

      const unlistenPhase = await events.streamPhaseEvent.listen((event) => {
        const payload: StreamPhaseEvent = event.payload;
        setPhase(payload.phase);
        if (payload.kind) setWorkKind(payload.kind);
      });

      // The backend ends every `loading_started` with exactly one of completed
      // or failed, so only those end a load. Other events (e.g. `unloaded` from
      // the idle watcher) aren't ordered against an in-flight load and must not
      // clear it.
      const unlistenModel = await listen<ModelStateEvent>(
        "model-state-changed",
        (event) => {
          const type = event.payload.event_type;
          if (type === "loading_started") {
            clearTimeout(modelLoadTimerRef.current);
            setModelLoading(true);
            setModelLoadSlow(false);
            modelLoadTimerRef.current = setTimeout(
              () => setModelLoadSlow(true),
              SLOW_MODEL_LOAD_MS,
            );
          } else if (
            type === "loading_completed" ||
            type === "loading_failed"
          ) {
            clearTimeout(modelLoadTimerRef.current);
            setModelLoading(false);
            setModelLoadSlow(false);
          }
        },
      );

      // The resting bar shows only once this page can hear about it.
      void commands.barReady();

      return () => {
        unlistenShow();
        unlistenHide();
        unlistenEdit();
        unlistenReview();
        unlistenCommand();
        unlistenReady();
        unlistenLevel();
        unlistenStream();
        unlistenPhase();
        unlistenModel();
        clearTimeout(modelLoadTimerRef.current);
        clearTimeout(silenceTimerRef.current);
      };
    };

    setupEventListeners();
  }, []);

  // Elapsed capture timer starts only once microphone samples are flowing.
  useEffect(() => {
    if (!isVisible || !captureReady) return;
    if (state !== "streaming" && state !== "recording") return;
    const id = setInterval(() => setElapsed((e) => e + 1), 1000);
    return () => clearInterval(id);
  }, [state, isVisible, captureReady]);

  // Stick to the bottom as text streams in — but only while pinned, so a user who
  // has scrolled up to read history isn't yanked back down by the next chunk.
  useLayoutEffect(() => {
    const el = capRef.current;
    if (!el) return;
    // Fade the top edge only once text actually overflows the cap.
    setOverflowing(el.scrollHeight > el.clientHeight + 1);
    if (pinnedRef.current) el.scrollTop = el.scrollHeight;
  }, [streamText]);

  // `session` re-runs this when a new Live session starts mid-load (e.g. a
  // retry during a cold load), since the reset doesn't change the other deps.
  useEffect(() => {
    if (modelLoadSlow && state === "streaming") setLoadNoticeShown(true);
  }, [modelLoadSlow, state, session]);

  // Each fresh streaming session starts pinned to the bottom, fade cleared.
  useEffect(() => {
    pinnedRef.current = true;
    setOverflowing(false);
  }, [session]);

  if (!isVisible) return null;

  // Re-pin when the user is within ~a line of the bottom; unpin otherwise.
  const handleStreamScroll = () => {
    const el = capRef.current;
    if (!el) return;
    pinnedRef.current = el.scrollHeight - el.scrollTop - el.clientHeight <= 16;
  };

  const fmtTime = (s: number) =>
    `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

  const transcribingLabel = modelLoading
    ? t("overlay.loadingModel")
    : t("overlay.transcribing");

  // ---- Shared building blocks (one visual language for every overlay form) ----
  const levelTrace = (
    <div className={`strace ${captureReady ? "ready" : "arming"}`}>
      {trace.map((v, i) => (
        <i
          key={i}
          style={{
            height: `${Math.max(2, Math.min(20, 2 + Math.pow(v, 0.7) * 18))}px`,
          }}
        />
      ))}
    </div>
  );

  const cancelBtn = (
    <button
      className="sx"
      aria-label="cancel"
      onClick={() => commands.cancelOperation()}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path
          d="M4 4 L12 12 M12 4 L4 12"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="square"
        />
      </svg>
    </button>
  );

  // The finish button is also the lamp: violet and pulsing once the microphone
  // is heard. Pressing the shortcut again does the same.
  const finishBtn = (
    <button
      className={`sfinish ${captureReady ? "ready" : "arming"}`}
      aria-label={t("overlay.finish")}
      onClick={() => commands.finishDictation()}
    >
      <i />
    </button>
  );

  // cancel | level trace | time + finish — the same row in the small bar and
  // the Live panel, so opening is a pure width change.
  const listeningRow = (
    <div className="sbase">
      {cancelBtn}
      {silent ? (
        <span className="swork-label" role="alert">
          {t("overlay.noSound")}
        </span>
      ) : (
        levelTrace
      )}
      {!silent && <span className="stimer">{fmtTime(elapsed)}</span>}
      {finishBtn}
    </div>
  );

  // cancel | label | spinner, each where the listening row had its like.
  const workingRow = (label: string) => (
    <div className="sbase">
      {cancelBtn}
      <span className="swork-label">{label}</span>
      <span className="sspinner" />
    </div>
  );

  // ---- Between dictations: the small pill, its hint or its menu.
  if (state === "resting") {
    return (
      <div dir={direction} className={`ov-stage on-band ${position}`}>
        <RestingBar key={session} keys={dictateKeys} microphone={microphone} />
      </div>
    );
  }

  // ---- A timer, an alarm or a reminder rings.
  if (state === "time-up" || state === "reminder-up") {
    return (
      <div dir={direction} className={`ov-stage on-band ${position}`}>
        <TimeUpCard />
      </div>
    );
  }

  // ---- A finished dictation, to check before it is pasted.
  if (state === "review") {
    return (
      <div dir={direction} className={`ov-stage on-band ${position}`}>
        <ReviewCard key={session} text={reviewText} />
      </div>
    );
  }

  // ---- Live overlay: a pill that sculpts open into a panel ----
  if (state === "streaming") {
    const hasText =
      streamText.committed.length > 0 || streamText.tentative.length > 0;
    const working = phase === "working";
    // While listening, a slow model load opens the panel with a notice where the
    // text would be, so speech that isn't transcribing yet doesn't look ignored.
    const loadingNotice = modelLoadSlow && !working && !hasText;
    // Keep the panel open whenever there's text — even while finalizing — so the
    // transcript stays put under a working spinner instead of collapsing and
    // squishing the text mid-stream. Only fall back to the small working pill
    // when there was no text to preserve.
    const open = hasText || loadingNotice || (loadNoticeShown && !working);
    const collapsed = working && !hasText;

    return (
      <div dir={direction} className={`ov-stage on-band ${position}`}>
        <div
          key={session}
          className={`scard ${open ? "open" : ""} ${collapsed ? "working" : ""} ${
            isVisible ? "" : "leaving"
          }`}
        >
          <div className="stext">
            <div className="stext-clip">
              <div
                className={`stext-cap ${overflowing ? "overflowing" : ""}`}
                ref={capRef}
                onScroll={handleStreamScroll}
              >
                <p>
                  {loadingNotice && (
                    <span className="sloading">
                      {t("overlay.loadingModel")}
                    </span>
                  )}
                  <span className="committed">
                    {streamText.committed ? streamText.committed + " " : ""}
                  </span>
                  <span className="tentative">{streamText.tentative}</span>
                  {/* Drop the blinking caret once finalizing — it's no longer
                      capturing, and a static spinner conveys the work. */}
                  {!working && !loadingNotice && <span className="scaret" />}
                </p>
              </div>
            </div>
          </div>
          {working
            ? workingRow(
                workKind === "polishing"
                  ? t("overlay.processing")
                  : transcribingLabel,
              )
            : listeningRow}
        </div>
      </div>
    );
  }

  // ---- Voice edit preview (mockup A): the change marked inline; Enter (or
  // Replace) pastes it over the selection, Esc (or Keep original) leaves it.
  // New text (nothing was selected) has no change to mark.
  if (state === "voice-edit" && editPreview) {
    const newText = editPreview.before === "";
    return (
      <div dir={direction} className={`ov-stage on-band ${position}`}>
        <div className="scard eedit" role="dialog" aria-live="polite">
          <div className="esaid">
            {editPreview.instruction ? (
              <>
                {t("overlay.voiceEdit.said")} <b>{editPreview.instruction}</b>
              </>
            ) : (
              <b>{t("overlay.voiceEdit.fix")}</b>
            )}
          </div>
          <p className="ediff">
            {newText
              ? editPreview.after
              : wordDiff(editPreview.before, editPreview.after).map(
                  (piece, i) =>
                    piece.kind === "removed" ? (
                      <del key={i}>{piece.text}</del>
                    ) : piece.kind === "added" ? (
                      <ins key={i}>{piece.text}</ins>
                    ) : (
                      <span key={i}>{piece.text}</span>
                    ),
                )}
          </p>
          {editPreview.checks && editPreview.checks.length > 0 && (
            <EditChecks checks={editPreview.checks} />
          )}
          <div className="ekeys">
            <button className="ekey" onClick={() => commands.rejectVoiceEdit()}>
              <kbd>{t("overlay.voiceEdit.keepKey")}</kbd>{" "}
              {t(
                newText
                  ? "overlay.voiceEdit.discard"
                  : "overlay.voiceEdit.keep",
              )}
            </button>
            <button
              className="ekey primary"
              onClick={() => commands.acceptVoiceEdit()}
            >
              <kbd>{t("overlay.voiceEdit.replaceKey")}</kbd>{" "}
              {t(
                newText
                  ? "overlay.voiceEdit.insert"
                  : "overlay.voiceEdit.replace",
              )}
            </button>
          </div>
        </div>
      </div>
    );
  }

  // ---- Several apps fit a spoken command: a number key or a click picks one.
  const choices = commandReport?.apps ?? commandReport?.files;
  if (state === "command-choice" && choices) {
    return (
      <div dir={direction} className={`ov-stage on-band ${position}`}>
        <div className="scard cchoice" role="dialog" aria-live="polite">
          <div className="cchoice-head">
            <span>
              {t("overlay.command.which", {
                name: commandReport?.name,
                count: choices.length,
              })}
            </span>
            <button
              className="ekey"
              onClick={() => commands.answerCommandChoice(null)}
            >
              <kbd>{t("overlay.voiceEdit.keepKey")}</kbd>{" "}
              {t("overlay.command.close")}
            </button>
          </div>
          {choices.map((choice, place) => (
            <button
              key={place}
              className="cchoice-row"
              onClick={() => commands.answerCommandChoice(place)}
            >
              <kbd>{place + 1}</kbd>
              <span>{choice.name}</span>
              {choice.folder && choice.changed && (
                <small>
                  {t("overlay.command.fileFrom", {
                    folder: choice.folder,
                    date: formatShortDate(choice.changed, i18n.language),
                  })}
                </small>
              )}
            </button>
          ))}
        </div>
      </div>
    );
  }

  // ---- How a spoken command went; the line hides itself.
  if (state === "command" && commandReport) {
    const { kind, length_ms, left_ms, at_ms, ...values } = commandReport;
    const words = (ms?: number | null) =>
      ms ? formatLength(ms, i18n.language) : "";
    const label = kind === "no-timer" && length_ms ? "no-timer-length" : kind;
    const mark = COMMAND_MARKS[kind];
    const failed = COMMAND_FAILURES.includes(kind);
    return (
      <div
        dir={direction}
        className={`ov-stage on-band ${position} ov-fade ${isVisible ? "show" : ""}`}
      >
        <div
          className="scard compact cnotice ccommand"
          role={failed || mark === "?" ? "alert" : "status"}
        >
          <div className="sbase">
            <span
              className={`snotice ${mark ? "plain" : failed ? "" : "done"}`}
              aria-hidden="true"
            >
              {mark ?? (failed ? "!" : "✓")}
            </span>
            <span className="swork-label">
              {t(`overlay.command.${label}`, {
                ...values,
                length: words(length_ms),
                left: words(left_ms),
                at: at_ms ? formatWhen(at_ms, i18n.language) : "",
                now: formatNow(i18n.language),
              })}
            </span>
          </div>
        </div>
      </div>
    );
  }

  // ---- Minimal overlay: exactly one row at a time — waveform (recording), or a
  // spinner + label (transcribing / processing). Never both. The bar keeps its
  // width, and the cancel button is in both rows, so nothing moves.
  const working = state === "transcribing" || state === "processing";
  const workLabel =
    state === "processing" ? t("overlay.processing") : transcribingLabel;

  // Something failed (a paste: the text is on the clipboard instead), or a
  // quick note or Custom Word was added. No cancel button; the notice hides itself.
  if (isNotice(state)) {
    const added =
      state === "note-added" ||
      state === "word-added" ||
      state === "word-known" ||
      state === "moment-marked" ||
      state === "nothing-to-fix";
    // A cancel can be taken back while its notice shows.
    const cancelled = state === "cancelled";
    return (
      <div
        dir={direction}
        className={`ov-stage on-band ${position} ov-fade ${isVisible ? "show" : ""}`}
      >
        <div
          className="scard compact cnotice"
          role={added || cancelled ? "status" : "alert"}
        >
          <div className="sbase">
            <span
              className={`snotice ${added ? "done" : ""} ${cancelled ? "plain" : ""}`}
              aria-hidden="true"
            >
              {added ? "✓" : cancelled ? "×" : "!"}
            </span>
            <span className="swork-label">
              {t(NOTICE_KEYS[state], { keys: PASTE_KEYS })}
            </span>
            {cancelled && (
              <button
                className="sundo"
                onClick={() => commands.undoCancelledDictation()}
              >
                {t("overlay.undo")}
              </button>
            )}
          </div>
        </div>
      </div>
    );
  }

  return (
    <div
      dir={direction}
      className={`ov-stage on-band ${position} ov-fade ${isVisible ? "show" : ""}`}
    >
      <div className={`scard compact ${silent && !working ? "cnotice" : ""}`}>
        {working ? workingRow(workLabel) : listeningRow}
      </div>
    </div>
  );
};

export default RecordingOverlay;

/** One warning line: the numbers, names or negation the edit changed unasked. */
function EditChecks({ checks }: { checks: EditCheck[] }) {
  const { t } = useTranslation();
  const parts = checks.map((check) => {
    if (check.kind === "numbers") {
      if (check.lost.length && check.added.length)
        return t("overlay.voiceEdit.checkNumbers", {
          lost: check.lost.join(", "),
          added: check.added.join(", "),
        });
      if (check.lost.length)
        return t("overlay.voiceEdit.checkNumbersLost", {
          lost: check.lost.join(", "),
        });
      return t("overlay.voiceEdit.checkNumbersAdded", {
        added: check.added.join(", "),
      });
    }
    if (check.kind === "names")
      return t("overlay.voiceEdit.checkNames", { lost: check.lost.join(", ") });
    return t("overlay.voiceEdit.checkNegation");
  });
  const line = `${t("overlay.voiceEdit.check")} ${parts.join(" · ")}`;
  return (
    <div className="echeck" role="alert" title={line}>
      {line}
    </div>
  );
}
