import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  events,
  type MeetingUse,
  type UsageStats,
  type UsageTotals,
} from "@/bindings";
import { SettingsGroup } from "../ui/SettingsGroup";
import { Tooltip } from "../ui/Tooltip";
import { DailyGoal } from "./DailyGoal";
import {
  SPEAKING_WPM,
  TYPING_WPM,
  lastDays,
  minutesSaved,
  weekStart,
} from "./usage";

/** One figure and what it counts. */
const Figure: React.FC<{ value: number; label: string }> = ({
  value,
  label,
}) => {
  const { i18n } = useTranslation();
  return (
    <div className="flex min-w-0 flex-1 flex-col justify-between gap-1 px-4 py-3.5">
      <dt className="text-[13px] leading-snug text-ink-2">{label}</dt>
      <dd className="font-display text-[30px] font-semibold leading-none">
        {new Intl.NumberFormat(i18n.language).format(value)}
      </dd>
    </div>
  );
};

/** Words per day as bars on one baseline, today on the right. */
const WeekChart: React.FC<{ words: number[] }> = ({ words }) => {
  const { t, i18n } = useTranslation();
  const days = lastDays(words.length, i18n.language);
  const most = Math.max(...words, 1);
  return (
    <ul
      aria-label={t("insights.week.title")}
      className="flex items-end justify-between px-4 pt-2"
    >
      {words.map((count, i) => {
        const name = t("insights.week.day", {
          day: days[i],
          count,
          shown: new Intl.NumberFormat(i18n.language).format(count),
        });
        const today = i === words.length - 1;
        // Today and the busiest day carry their number; the rest on hover.
        const labelled = count > 0 && (today || count === most);
        return (
          <Tooltip key={i} text={name} className="flex-1">
            <li
              aria-label={name}
              tabIndex={0}
              className="group flex flex-col items-center focus:outline-none"
            >
              <span className="flex h-36 w-full flex-col items-center justify-end border-b border-line-strong">
                {labelled && (
                  <span
                    aria-hidden="true"
                    className="mb-1 font-display text-[13px] leading-none text-ink-2"
                  >
                    {new Intl.NumberFormat(i18n.language).format(count)}
                  </span>
                )}
                {count > 0 && (
                  <span
                    className="w-6 rounded-t-[4px] bg-logo-primary transition-opacity group-hover:opacity-75 group-focus-visible:opacity-75"
                    style={{ height: `${Math.max(3, (count / most) * 84)}%` }}
                  />
                )}
              </span>
              <span
                aria-hidden="true"
                className={`py-2 font-display text-[13px] leading-none ${
                  today ? "font-semibold text-text" : "text-ink-2"
                }`}
              >
                {days[i]}
              </span>
            </li>
          </Tooltip>
        );
      })}
    </ul>
  );
};

/** This week's words against the week before, in one sentence. */
const Compared: React.FC<{ words: number; before: number }> = ({
  words,
  before,
}) => {
  const { t, i18n } = useTranslation();
  const change = words - before;
  return (
    <p className="border-t border-line px-4 py-3 text-sm text-ink-2">
      {t(
        change === 0
          ? "insights.week.same"
          : change > 0
            ? "insights.week.more"
            : "insights.week.fewer",
        {
          count: Math.abs(change),
          shown: new Intl.NumberFormat(i18n.language).format(Math.abs(change)),
        },
      )}
    </p>
  );
};

/** Where the words went, as bars from one edge. */
const TopApps: React.FC<{ apps: UsageStats["top_apps"] }> = ({ apps }) => {
  const { t, i18n } = useTranslation();
  const most = Math.max(...apps.map((app) => app.words), 1);
  return (
    <ul aria-label={t("insights.apps")} className="space-y-3 px-4 py-4">
      {apps.map((app) => (
        <li key={app.name}>
          <span className="flex items-baseline justify-between gap-3 text-sm">
            <span className="truncate">{app.name}</span>
            <span className="shrink-0 font-display text-[13px] text-ink-2">
              {t("insights.words", {
                count: app.words,
                shown: new Intl.NumberFormat(i18n.language).format(app.words),
              })}
            </span>
          </span>
          <span
            aria-hidden="true"
            className="mt-1.5 block h-2 rounded-e-[4px] bg-logo-primary"
            style={{ width: `${Math.max(1, (app.words / most) * 100)}%` }}
          />
        </li>
      ))}
    </ul>
  );
};

/** How much has been dictated: the last seven days, then everything kept. */
export const InsightsPage: React.FC = () => {
  const { t } = useTranslation();
  const [usage, setUsage] = useState<UsageStats | null>(null);
  const [totals, setTotals] = useState<UsageTotals | null>(null);
  const [met, setMet] = useState<MeetingUse | null>(null);

  const load = useCallback(async () => {
    // getTimezoneOffset is minutes behind UTC; the backend wants east positive.
    const utcOffset = -new Date().getTimezoneOffset();
    try {
      const [week, all, meetings] = await Promise.all([
        commands.getUsageStats(utcOffset),
        commands.getUsageTotals(utcOffset),
        commands.getMeetingUse(weekStart(new Date())),
      ]);
      if (week.status === "ok") setUsage(week.data);
      if (all.status === "ok") setTotals(all.data);
      if (meetings.status === "ok") setMet(meetings.data);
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

  if (!usage) return null;

  const saved = minutesSaved(
    usage.words,
    usage.words_per_minute ?? SPEAKING_WPM,
  );

  return (
    <div className="mx-auto w-full max-w-4xl space-y-8">
      <SettingsGroup title={t("insights.week.heading")}>
        {usage.dictations === 0 ? (
          <p className="px-4 py-6 text-sm text-ink-2">{t("insights.none")}</p>
        ) : (
          <>
            <dl className="flex divide-x divide-line rtl:divide-x-reverse">
              <Figure value={usage.words} label={t("insights.wordsLabel")} />
              <Figure
                value={usage.dictations}
                label={t("insights.dictationsLabel")}
              />
              {usage.words_per_minute !== null && (
                <Figure
                  value={usage.words_per_minute}
                  label={t("insights.speedLabel")}
                />
              )}
              {saved > 0 && (
                <Figure
                  value={saved}
                  label={t("insights.savedLabel", { typing: TYPING_WPM })}
                />
              )}
            </dl>
            <WeekChart words={usage.daily_words} />
            {usage.previous_words !== null && (
              <Compared words={usage.words} before={usage.previous_words} />
            )}
          </>
        )}
      </SettingsGroup>
      <DailyGoal today={usage.daily_words[usage.daily_words.length - 1] ?? 0} />
      {met && met.meetings > 0 && (
        <SettingsGroup title={t("insights.meetings.heading")}>
          <dl className="flex divide-x divide-line rtl:divide-x-reverse">
            <Figure value={met.meetings} label={t("insights.meetings.count")} />
            <Figure
              value={Math.round(met.ms / 60_000)}
              label={t("insights.meetings.minutes")}
            />
          </dl>
        </SettingsGroup>
      )}
      {usage.top_apps.length > 0 && (
        <SettingsGroup title={t("insights.apps")}>
          <TopApps apps={usage.top_apps} />
        </SettingsGroup>
      )}
      {totals && totals.words > 0 && (
        <SettingsGroup
          title={t("insights.total.heading")}
          description={t("insights.total.note")}
        >
          <dl className="flex divide-x divide-line rtl:divide-x-reverse">
            <Figure value={totals.words} label={t("insights.wordsLabel")} />
            <Figure
              value={totals.dictations}
              label={t("insights.dictationsLabel")}
            />
            {totals.streak_days > 0 && (
              <Figure
                value={totals.streak_days}
                label={t("insights.total.streak")}
              />
            )}
          </dl>
        </SettingsGroup>
      )}
    </div>
  );
};
