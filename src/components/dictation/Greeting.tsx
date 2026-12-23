import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { AudioLines, Flame, Gauge } from "lucide-react";
import {
  commands,
  events,
  type UsageStats,
  type UsageTotals,
} from "@/bindings";

const partOfDay = (hour: number) =>
  hour < 5 || hour >= 18 ? "evening" : hour < 12 ? "morning" : "afternoon";

/** The first page's title, with how much has been dictated beside it. */
export const Greeting: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [week, setWeek] = useState<UsageStats | null>(null);
  const [totals, setTotals] = useState<UsageTotals | null>(null);

  const load = useCallback(async () => {
    const utcOffset = -new Date().getTimezoneOffset();
    try {
      const [stats, all] = await Promise.all([
        commands.getUsageStats(utcOffset),
        commands.getUsageTotals(utcOffset),
      ]);
      if (stats.status === "ok") setWeek(stats.data);
      if (all.status === "ok") setTotals(all.data);
    } catch (error) {
      console.error("Failed to load usage:", error);
    }
  }, []);

  useEffect(() => {
    load();
    const unlisten = events.historyUpdatePayload.listen(() => load());
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [load]);

  const shown = (value: number) =>
    new Intl.NumberFormat(i18n.language).format(value);
  const figures = [
    totals && totals.streak_days > 1
      ? {
          icon: Flame,
          text: t("console.streak", { count: totals.streak_days }),
        }
      : null,
    totals && totals.words > 0
      ? {
          icon: AudioLines,
          text: t("insights.words", {
            count: totals.words,
            shown: shown(totals.words),
          }),
        }
      : null,
    week?.words_per_minute
      ? {
          icon: Gauge,
          text: t("console.speed", { speed: shown(week.words_per_minute) }),
        }
      : null,
  ].filter((figure) => figure !== null);

  return (
    <header className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
      <h1 className="font-title text-title leading-tight">
        {t(`console.greeting.${partOfDay(new Date().getHours())}`)}
      </h1>
      {figures.length > 0 && (
        <ul
          aria-label={t("console.figures")}
          className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[13px] text-ink-2"
        >
          {figures.map(({ icon: Icon, text }) => (
            <li key={text} className="flex items-center gap-1.5">
              <Icon className="size-4 text-logo-primary" aria-hidden="true" />
              {text}
            </li>
          ))}
        </ul>
      )}
    </header>
  );
};
