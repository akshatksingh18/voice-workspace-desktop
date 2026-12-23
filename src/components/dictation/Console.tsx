import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type MicrophoneTest } from "@/bindings";
import { Button } from "../ui/Button";
import { Keycaps } from "../shared/Keycaps";
import { useSettings } from "../../hooks/useSettings";
import { useOsType } from "../../hooks/useOsType";
import { useModelStore } from "../../stores/modelStore";
import { formatKeyCombination } from "../../lib/utils/keyboard";
import {
  isDefaultMicrophone,
  microphoneStandIn,
  systemDefaultMicrophone,
} from "@/lib/utils/microphones";

// Microphone test thresholds, in dB below full scale (peak).
const QUIET_PEAK_DB = -45;
const CLIPPING_PEAK_DB = -1;

/** The other shortcuts worth having in sight, when they have keys. */
const LISTED_SHORTCUTS = [
  "paste_last",
  "quick_note",
  "word_for_word",
  "mark_moment",
  "voice_edit",
];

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

/** Whether a dictation is being recorded right now. */
const useRecording = () => {
  const [recording, setRecording] = useState(false);
  useEffect(() => {
    const unlisten = events.recordingStateEvent.listen(({ payload }) =>
      setRecording(payload.phase === "started" || payload.phase === "locked"),
    );
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);
  return recording;
};

const Part: React.FC<{
  title: string;
  children: React.ReactNode;
  className?: string;
}> = ({ title, children, className = "" }) => (
  <section className={`border-t border-line px-4 py-3 ${className}`}>
    <h2 className="mb-1.5 font-display text-[13px] text-ink-2">{title}</h2>
    {children}
  </section>
);

/** What the app is ready to do, with which keys, microphone and model. */
export const Console: React.FC<{ className?: string }> = ({
  className = "",
}) => {
  const { t } = useTranslation();
  const { getSetting, audioDevices } = useSettings();
  const osType = useOsType();
  const { currentModel, models } = useModelStore();
  const recording = useRecording();
  const [micCheck, setMicCheck] = useState<MicCheck>({ status: "idle" });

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

  const bindings = getSetting("bindings") ?? {};
  const dictateKey = bindings.transcribe?.current_binding;
  const shortcuts = LISTED_SHORTCUTS.flatMap((id) => {
    const keys = bindings[id]?.current_binding;
    return keys ? [{ id, keys: formatKeyCombination(keys, osType) }] : [];
  });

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
      ? t("console.defaultMicrophone", { name: systemDefault })
      : t("console.systemDefault")
    : selected;

  return (
    <aside
      aria-label={t("console.title")}
      className={`on-band overflow-hidden rounded-xl bg-band max-[799px]:grid max-[799px]:grid-cols-2 max-[799px]:grid-rows-[auto_1fr] ${className}`}
    >
      <div className="px-4 pb-4 pt-3.5">
        <p className="flex items-center gap-2.5 font-display text-[22px] font-semibold leading-tight">
          <span
            aria-hidden="true"
            className={`size-3 shrink-0 rounded-full ${
              recording
                ? "animate-pulse bg-band-signal motion-reduce:animate-none"
                : ready
                  ? "bg-moss"
                  : "border-2 border-line-strong"
            }`}
          />
          <span>
            {recording
              ? t("console.listening")
              : ready
                ? t("console.ready")
                : t("console.notReady")}
          </span>
        </p>
        {ready ? (
          dictateKey && (
            <>
              <div className="mt-3.5">
                <Keycaps binding={dictateKey} osType={osType} />
              </div>
              <p className="mt-3 text-[13px] leading-snug text-ink-2">
                {t(
                  `settings.general.shortcutActivation.descriptions.${
                    getSetting("shortcut_activation") ?? "hold_or_toggle"
                  }`,
                )}
              </p>
            </>
          )
        ) : (
          <p className="mt-2 text-[13px] leading-snug text-ink-2">
            {t("console.noModel")}
          </p>
        )}
      </div>

      {shortcuts.length > 0 && (
        <Part
          title={t("console.shortcuts")}
          className="max-[799px]:col-start-2 max-[799px]:row-span-2 max-[799px]:row-start-1 max-[799px]:border-s max-[799px]:border-t-0"
        >
          <dl className="space-y-1.5 text-[13px] leading-snug">
            {shortcuts.map(({ id, keys }) => (
              <div
                key={id}
                className="flex items-baseline justify-between gap-3"
              >
                <dt>{t(`settings.general.shortcut.bindings.${id}.name`)}</dt>
                <dd className="shrink-0 font-display text-ink-2">{keys}</dd>
              </div>
            ))}
          </dl>
        </Part>
      )}

      <Part title={t("console.microphone")}>
        <p className="break-words text-[13px] leading-snug">{microphone}</p>
        {standIn && (
          <p className="mt-1 text-[13px] leading-snug text-ink-2" role="status">
            {t("console.microphoneAway", {
              name: standIn.name ?? t("console.systemDefault"),
            })}
          </p>
        )}
        <Button
          onClick={testMicrophone}
          disabled={micCheck.status === "listening"}
          variant="secondary"
          size="sm"
          className="mt-2.5"
        >
          {micCheck.status === "listening"
            ? t("console.micTest.listening")
            : t("console.micTest.button")}
        </Button>
        {micCheck.status === "done" && (
          <p className="mt-2 text-[13px] leading-snug text-ink-2" role="status">
            {t(`console.micTest.${micVerdict(micCheck.result)}`, {
              peak: Math.round(micCheck.result.peak_db),
            })}
          </p>
        )}
        {micCheck.status === "failed" && (
          <p className="mt-2 text-[13px] leading-snug text-ink-2" role="status">
            {t("console.micTest.failed", { error: micCheck.error })}
          </p>
        )}
      </Part>
    </aside>
  );
};
