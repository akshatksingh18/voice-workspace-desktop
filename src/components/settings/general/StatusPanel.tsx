import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Copy } from "lucide-react";
import {
  commands,
  events,
  type HistoryEntry,
  type MicrophoneTest,
  type UsageStats,
  type UsageTotals,
} from "@/bindings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { Button } from "../../ui/Button";
import { useSettings } from "../../../hooks/useSettings";
import { useOsType } from "../../../hooks/useOsType";
import { useModelStore } from "../../../stores/modelStore";
import { formatKeyCombination } from "../../../lib/utils/keyboard";
import { copyToClipboard } from "../history/clipboard";
import { historyDeliveryText } from "../history/deliveryText";
import { formatDateTime } from "@/utils/dateFormat";
import {
  isDefaultMicrophone,
  microphoneStandIn,
  systemDefaultMicrophone,
} from "@/lib/utils/microphones";

// History rows to scan for the newest one that has text.
const RECENT_ENTRIES = 5;

// Time saved compares typing with speaking the same words (words per minute);
// the measured speaking speed replaces the assumed one once it is known.
export const TYPING_WPM = 40;
export const SPEAKING_WPM = 150;

/** Whole minutes saved by speaking `words` instead of typing them. */
export const minutesSaved = (words: number, speakingWpm = SPEAKING_WPM) =>
  Math.round(words / TYPING_WPM - words / Math.max(speakingWpm, TYPING_WPM));

/** Short weekday names for the week strip, oldest first, today last. */
const weekDays = (count: number, locale: string) => {
  const format = new Intl.DateTimeFormat(locale, { weekday: "short" });
  const today = new Date();
  return Array.from({ length: count }, (_, i) => {
    const day = new Date(today);
    day.setDate(today.getDate() - (count - 1 - i));
    return format.format(day);
  });
};

// Microphone test thresholds, in dB below full scale (peak).
const QUIET_PEAK_DB = -45;
const CLIPPING_PEAK_DB = -1;

type MicCheck =
  | { status: "idle" }
  | { status: "listening" }
  | { status: "done"; result: MicrophoneTest }
  | { status: "failed"; error: string };

/** Which message a finished test shows. */
const micVerdict = (result: MicrophoneTest) => {
  if (result.silent) return "silent";
  if (result.peak_db < QUIET_PEAK_DB) return "quiet";
  if (result.peak_db > CLIPPING_PEAK_DB) return "loud";
  return "good";
};

/** Words per day as small bars, today on the right (Wispr Flow's Insights). */
const WeekStrip: React.FC<{
  words: number[];
  days: string[];
  label: (day: string, count: number) => string;
  title: string;
}> = ({ words, days, label, title }) => {
  const most = Math.max(...words, 1);
  return (
    <div className="mt-2 flex items-end gap-1.5" role="list" aria-label={title}>
      {words.map((count, i) => (
        <div
          key={i}
          role="listitem"
          aria-label={label(days[i], count)}
          title={label(days[i], count)}
          className="flex w-7 flex-col items-center gap-0.5"
        >
          <div className="flex h-8 w-3 items-end rounded-sm bg-line/40">
            <div
              className={`w-full rounded-sm ${
                count > 0 ? "bg-logo-primary" : ""
              } ${i === words.length - 1 ? "" : "opacity-70"}`}
              style={{
                height: count > 0 ? `${Math.max(8, (count / most) * 100)}%` : 0,
              }}
            />
          </div>
          <span className="text-[10px] leading-none text-ink-3">{days[i]}</span>
        </div>
      ))}
    </div>
  );
};

const Row: React.FC<{ label: string; children: React.ReactNode }> = ({
  label,
  children,
}) => (
  <div className="px-4 py-3 flex items-start gap-4">
    <div className="w-32 shrink-0 text-sm text-ink-3">{label}</div>
    <div className="min-w-0 flex-1 text-sm">{children}</div>
  </div>
);

/** What the app is ready to do, with which microphone, and what it last typed. */
export const StatusPanel: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { getSetting, audioDevices } = useSettings();
  const osType = useOsType();
  const { currentModel, models } = useModelStore();
  const romanHinglish = getSetting("roman_hinglish_enabled") ?? false;
  const [last, setLast] = useState<HistoryEntry | null>(null);
  const [copied, setCopied] = useState(false);
  const [micCheck, setMicCheck] = useState<MicCheck>({ status: "idle" });
  const [usage, setUsage] = useState<UsageStats | null>(null);
  const [totals, setTotals] = useState<UsageTotals | null>(null);

  const testMicrophone = async () => {
    setMicCheck({ status: "listening" });
    try {
      const result = await commands.testMicrophone();
      setMicCheck(
        result.status === "ok"
          ? { status: "done", result: result.data }
          : { status: "failed", error: result.error },
      );
    } catch (error) {
      setMicCheck({ status: "failed", error: String(error) });
    }
  };

  const loadLast = useCallback(async () => {
    try {
      const result = await commands.getHistoryEntries(
        null,
        RECENT_ENTRIES,
        null,
        null,
      );
      if (result.status === "ok") {
        setLast(
          result.data.entries.find((entry) =>
            historyDeliveryText(entry, romanHinglish)?.trim(),
          ) ?? null,
        );
      }
    } catch (error) {
      console.error("Failed to load the last dictation:", error);
    }
  }, [romanHinglish]);

  const loadUsage = useCallback(async () => {
    // getTimezoneOffset is minutes behind UTC; the backend wants east positive.
    const utcOffset = -new Date().getTimezoneOffset();
    try {
      const result = await commands.getUsageStats(utcOffset);
      if (result.status === "ok") setUsage(result.data);
      const all = await commands.getUsageTotals(utcOffset);
      if (all.status === "ok") setTotals(all.data);
    } catch (error) {
      console.error("Failed to load usage:", error);
    }
  }, []);

  useEffect(() => {
    loadLast();
    loadUsage();
    const unlisten = events.historyUpdatePayload.listen(() => {
      loadLast();
      loadUsage();
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [loadLast, loadUsage]);

  const saved = usage
    ? minutesSaved(usage.words, usage.words_per_minute ?? SPEAKING_WPM)
    : 0;

  const bindings = getSetting("bindings") ?? {};
  const shortcut = (id: string) => {
    const binding = bindings[id]?.current_binding;
    return binding ? formatKeyCombination(binding, osType) : null;
  };
  const dictateKey = shortcut("transcribe");
  const pasteLastKey = shortcut("paste_last");

  const model = models.find((m) => m.id === currentModel);
  const ready = !!model?.is_downloaded;

  const selected = getSetting("selected_microphone") || "Default";
  const systemDefault = systemDefaultMicrophone(audioDevices);
  const standIn = microphoneStandIn(
    selected,
    getSetting("backup_microphones") ?? [],
    audioDevices,
  );
  const microphone = isDefaultMicrophone(selected)
    ? systemDefault
      ? t("settings.status.defaultMicrophone", { name: systemDefault })
      : t("settings.status.systemDefault")
    : selected;

  const lastText = last ? historyDeliveryText(last, romanHinglish) : undefined;

  const handleCopy = async () => {
    if (!lastText) return;
    if (await copyToClipboard(lastText)) {
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    }
  };

  return (
    <SettingsGroup title={t("settings.status.title")}>
      <Row label={t("settings.status.dictation")}>
        {ready ? (
          <span>
            <span className="font-medium">{t("settings.status.ready")}</span>
            {dictateKey && (
              <>
                {" — "}
                {t("settings.status.pressToDictate", { shortcut: dictateKey })}
              </>
            )}
          </span>
        ) : (
          <span className="text-ink-2">{t("settings.status.noModel")}</span>
        )}
        {model && <div className="text-xs text-ink-3">{model.name}</div>}
      </Row>
      <Row label={t("settings.status.microphone")}>
        <div className="space-y-2">
          <span className="break-words">{microphone}</span>
          {standIn && (
            <p className="text-xs text-ink-2" role="status">
              {t("settings.status.microphoneAway", {
                name: standIn.name ?? t("settings.status.systemDefault"),
              })}
            </p>
          )}
          <div className="flex flex-wrap items-center gap-3">
            <Button
              onClick={testMicrophone}
              disabled={micCheck.status === "listening"}
              variant="secondary"
              size="sm"
            >
              {micCheck.status === "listening"
                ? t("settings.status.micTest.listening")
                : t("settings.status.micTest.button")}
            </Button>
            {micCheck.status === "done" && (
              <span className="text-xs text-ink-2" role="status">
                {t(`settings.status.micTest.${micVerdict(micCheck.result)}`, {
                  peak: Math.round(micCheck.result.peak_db),
                })}
              </span>
            )}
            {micCheck.status === "failed" && (
              <span className="text-xs text-ink-2" role="status">
                {t("settings.status.micTest.failed", {
                  error: micCheck.error,
                })}
              </span>
            )}
          </div>
        </div>
      </Row>
      <Row label={t("settings.status.lastDictation")}>
        {last && lastText ? (
          <div className="space-y-2">
            <p className="line-clamp-3 break-words whitespace-pre-wrap">
              {lastText}
            </p>
            <div className="flex flex-wrap items-center gap-3">
              <Button
                onClick={handleCopy}
                variant="secondary"
                size="sm"
                className="inline-flex items-center gap-1"
              >
                {copied ? (
                  <Check className="w-3.5 h-3.5" />
                ) : (
                  <Copy className="w-3.5 h-3.5" />
                )}
                {copied
                  ? t("settings.status.copied")
                  : t("settings.status.copy")}
              </Button>
              <span className="text-xs text-ink-3">
                {formatDateTime(String(last.timestamp), i18n.language)}
              </span>
              {pasteLastKey && (
                <span className="text-xs text-ink-3">
                  {t("settings.status.pasteAgainHint", {
                    shortcut: pasteLastKey,
                  })}
                </span>
              )}
            </div>
          </div>
        ) : (
          <span className="text-ink-2">{t("settings.status.nothingYet")}</span>
        )}
      </Row>
      {usage && (
        <Row label={t("settings.status.usage.label")}>
          {usage.dictations > 0 ? (
            <div>
              <span>
                {t("settings.status.usage.dictations", {
                  count: usage.dictations,
                })}
                {", "}
                {t("settings.status.usage.words", { count: usage.words })}
                {usage.words_per_minute !== null && (
                  <>
                    {" · "}
                    {t("settings.status.usage.speed", {
                      count: usage.words_per_minute,
                    })}
                  </>
                )}
              </span>
              {usage.top_apps.length > 0 && (
                <div className="text-xs text-ink-3">
                  {t("settings.status.usage.topApps", {
                    apps: usage.top_apps
                      .map((app) =>
                        t("settings.status.usage.appWords", {
                          app: app.name,
                          count: app.words,
                        }),
                      )
                      .join(", "),
                  })}
                </div>
              )}
              {saved > 0 && (
                <div className="text-xs text-ink-3">
                  {t("settings.status.usage.saved", {
                    count: saved,
                    typing: TYPING_WPM,
                  })}
                </div>
              )}
              <WeekStrip
                words={usage.daily_words}
                days={weekDays(usage.daily_words.length, i18n.language)}
                label={(day, count) =>
                  t("settings.status.usage.day", { day, count })
                }
                title={t("settings.status.usage.week")}
              />
            </div>
          ) : (
            <span className="text-ink-2">
              {t("settings.status.usage.none")}
            </span>
          )}
        </Row>
      )}
      {totals && totals.words > 0 && (
        <Row label={t("settings.status.totals.label")}>
          <div>
            <span>
              {t("settings.status.totals.dictations", {
                count: totals.dictations,
              })}
              {" · "}
              {t("settings.status.totals.words", { count: totals.words })}
              {totals.streak_days > 0 && (
                <>
                  {" · "}
                  {t("settings.status.totals.streak", {
                    count: totals.streak_days,
                  })}
                </>
              )}
            </span>
            <div className="text-xs text-ink-3">
              {t("settings.status.totals.note")}
            </div>
          </div>
        </Row>
      )}
    </SettingsGroup>
  );
};
