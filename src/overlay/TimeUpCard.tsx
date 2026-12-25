import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useTimers } from "@/hooks/useTimers";
import { formatLength, roundLateness } from "@/utils/dateFormat";

/** A timer rings: which one, one more minute, or stop. */
export const TimeUpCard: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { ringing } = useTimers();
  if (!ringing) return null;
  const { length_ms, late_ms } = ringing;
  const short = (ms: number) => formatLength(ms, i18n.language, "short");
  return (
    <div className="scard compact cnotice ccommand" role="alert">
      <div className="sbase">
        <span className="snotice" aria-hidden="true">
          {"!"}
        </span>
        <span className="swork-label">
          {late_ms === null
            ? t("overlay.timeUp.now", {
                length: formatLength(length_ms, i18n.language),
              })
            : t("overlay.timeUp.late", {
                length: short(length_ms),
                late: short(roundLateness(late_ms)),
              })}
        </span>
        <button
          className="sundo quiet"
          onClick={() => commands.answerTimer(true)}
        >
          {t("overlay.timeUp.more")}
        </button>
        <button className="sundo" onClick={() => commands.answerTimer(false)}>
          {t("overlay.timeUp.stop")}
        </button>
      </div>
    </div>
  );
};
