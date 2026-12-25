import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useTimers } from "@/hooks/useTimers";
import {
  formatCountdown,
  formatLength,
  formatTime,
  formatWhen,
  roundLateness,
} from "@/utils/dateFormat";
import { Button } from "../ui/Button";
import { SettingsGroup } from "../ui/SettingsGroup";

const Row: React.FC<{
  name: string;
  note: string;
  left?: string;
  children: React.ReactNode;
}> = ({ name, note, left, children }) => (
  <div className="flex items-center gap-4 px-6 py-3.5">
    <div className="min-w-0 flex-1">
      <p className="break-words text-sm font-medium">{name}</p>
      <p className="mt-0.5 text-[13px] text-ink-2">{note}</p>
    </div>
    {left && <span className="text-xl tabular-nums">{left}</span>}
    <div className="flex flex-1 justify-end gap-2">{children}</div>
  </div>
);

/** The timers, alarms and reminders, and one that rings. Nothing without any. */
export const TimerRows: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { running, ringing, now } = useTimers();
  if (!ringing && running.length === 0) return null;
  const length = (ms: number) => formatLength(ms, i18n.language);
  const when = (ms: number) => formatWhen(ms, i18n.language);
  const name = ({
    text,
    length_ms,
  }: {
    text: string | null;
    length_ms: number;
  }) => (text === null ? length(length_ms) : text || t("overlay.timeUp.alarm"));

  return (
    <SettingsGroup title={t("commandsPage.timers.title")}>
      {ringing && (
        <Row
          name={name(ringing)}
          note={
            ringing.late_ms === null
              ? ringing.text === null
                ? t("commandsPage.timers.up")
                : when(ringing.ends_at)
              : t("commandsPage.timers.upLate", {
                  late: length(roundLateness(ringing.late_ms)),
                })
          }
        >
          <Button variant="ghost" onClick={() => commands.answerTimer(true)}>
            {t(
              ringing.text === null
                ? "overlay.timeUp.more"
                : "overlay.timeUp.later",
            )}
          </Button>
          <Button onClick={() => commands.answerTimer(false)}>
            {t("overlay.timeUp.stop")}
          </Button>
        </Row>
      )}
      {running.map((timer, place) => (
        <Row
          key={`${timer.ends_at} ${place}`}
          name={name(timer)}
          note={
            timer.text === null
              ? t("commandsPage.timers.ringsAt", {
                  time: formatTime(timer.ends_at, i18n.language),
                })
              : when(timer.ends_at)
          }
          left={
            timer.text === null
              ? formatCountdown(timer.ends_at - now)
              : undefined
          }
        >
          <Button
            variant="secondary"
            onClick={() => commands.cancelTimer(timer.ends_at)}
          >
            {t("commandsPage.timers.cancel")}
          </Button>
        </Row>
      ))}
    </SettingsGroup>
  );
};
