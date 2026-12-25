import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useTimers } from "@/hooks/useTimers";
import {
  formatCountdown,
  formatLength,
  formatTime,
  roundLateness,
} from "@/utils/dateFormat";
import { Button } from "../ui/Button";
import { SettingsGroup } from "../ui/SettingsGroup";

const Row: React.FC<{
  length: string;
  note: string;
  left?: string;
  children: React.ReactNode;
}> = ({ length, note, left, children }) => (
  <div className="flex items-center gap-4 px-6 py-3.5">
    <div className="min-w-0 flex-1">
      <p className="text-sm font-medium">{length}</p>
      <p className="mt-0.5 text-[13px] text-ink-2">{note}</p>
    </div>
    {left && <span className="text-xl tabular-nums">{left}</span>}
    <div className="flex flex-1 justify-end gap-2">{children}</div>
  </div>
);

/** The running timers, and one that rings. Nothing without any. */
export const TimerRows: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { running, ringing, now } = useTimers();
  if (!ringing && running.length === 0) return null;
  const length = (ms: number) => formatLength(ms, i18n.language);

  return (
    <SettingsGroup title={t("commandsPage.timers.title")}>
      {ringing && (
        <Row
          length={length(ringing.length_ms)}
          note={
            ringing.late_ms === null
              ? t("commandsPage.timers.up")
              : t("commandsPage.timers.upLate", {
                  late: length(roundLateness(ringing.late_ms)),
                })
          }
        >
          <Button variant="ghost" onClick={() => commands.answerTimer(true)}>
            {t("overlay.timeUp.more")}
          </Button>
          <Button onClick={() => commands.answerTimer(false)}>
            {t("overlay.timeUp.stop")}
          </Button>
        </Row>
      )}
      {running.map((timer, place) => (
        <Row
          key={`${timer.ends_at} ${place}`}
          length={length(timer.length_ms)}
          note={t("commandsPage.timers.ringsAt", {
            time: formatTime(timer.ends_at, i18n.language),
          })}
          left={formatCountdown(timer.ends_at - now)}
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
