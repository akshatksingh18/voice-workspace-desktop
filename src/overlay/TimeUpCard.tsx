import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useTimers } from "@/hooks/useTimers";
import { formatLength, formatWhen, roundLateness } from "@/utils/dateFormat";

/** A timer, an alarm or a reminder rings: which one, a little later, or stop. */
export const TimeUpCard: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { ringing } = useTimers();
  if (!ringing) return null;
  const { ends_at, length_ms, late_ms, text } = ringing;
  const short = (ms: number) => formatLength(ms, i18n.language, "short");
  const at = formatWhen(ends_at, i18n.language);
  const late = late_ms === null ? "" : short(roundLateness(late_ms));
  const suffix = late ? "late" : "now";

  if (text) {
    return (
      <div className="scard cchoice creminder" role="alert">
        <p className="creminder-when">
          {t(`overlay.timeUp.reminder.${suffix}`, { at, late })}
        </p>
        <p className="creminder-text">{text}</p>
        <div className="ekeys">
          <button className="ekey" onClick={() => commands.answerTimer(true)}>
            {t("overlay.timeUp.later")}
          </button>
          <button
            className="ekey primary"
            onClick={() => commands.answerTimer(false)}
          >
            {t("overlay.timeUp.stop")}
          </button>
        </div>
      </div>
    );
  }

  const alarm = text === "";
  return (
    <div className="scard compact cnotice ccommand" role="alert">
      <div className="sbase">
        <span className="snotice" aria-hidden="true">
          {"!"}
        </span>
        <span className="swork-label">
          {alarm
            ? t(`overlay.timeUp.alarmAt.${suffix}`, { at, late })
            : t(`overlay.timeUp.${suffix}`, {
                length: late
                  ? short(length_ms)
                  : formatLength(length_ms, i18n.language),
                late,
              })}
        </span>
        <button
          className="sundo quiet"
          onClick={() => commands.answerTimer(true)}
        >
          {t(alarm ? "overlay.timeUp.later" : "overlay.timeUp.more")}
        </button>
        <button className="sundo" onClick={() => commands.answerTimer(false)}>
          {t("overlay.timeUp.stop")}
        </button>
      </div>
    </div>
  );
};
