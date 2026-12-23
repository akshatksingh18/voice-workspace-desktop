import React from "react";
import { useTranslation } from "react-i18next";
import { Dropdown } from "../ui/Dropdown";
import { SettingsGroup } from "../ui/SettingsGroup";
import { useSettings } from "../../hooks/useSettings";

const GOALS = [0, 250, 500, 1000, 2000, 5000];

/** A number of words to dictate each day, and how far today has come. */
export const DailyGoal: React.FC<{ today: number }> = ({ today }) => {
  const { t, i18n } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const goal = getSetting("daily_word_goal") ?? 0;
  const shown = (words: number) =>
    new Intl.NumberFormat(i18n.language).format(words);
  // A goal from a settings file may not be one of the offered ones.
  const goals = [...new Set([...GOALS, goal])].sort((a, b) => a - b);
  const progress =
    today >= goal
      ? t("insights.goal.reached", { today: shown(today), goal: shown(goal) })
      : t("insights.goal.progress", { today: shown(today), goal: shown(goal) });

  return (
    <SettingsGroup title={t("insights.goal.title")}>
      <div
        data-setting={t("insights.goal.title")}
        className="flex items-center justify-between gap-6 px-4 py-3"
      >
        <p className="text-sm text-ink-2">
          {goal === 0 ? t("insights.goal.description") : progress}
        </p>
        <Dropdown
          className="shrink-0"
          options={goals.map((words) => ({
            value: String(words),
            label:
              words === 0
                ? t("insights.goal.off")
                : t("insights.words", { count: words, shown: shown(words) }),
          }))}
          selectedValue={String(goal)}
          onSelect={(value) => updateSetting("daily_word_goal", Number(value))}
          disabled={isUpdating("daily_word_goal")}
        />
      </div>
      {goal > 0 && (
        <div className="px-4 py-4">
          <div
            role="progressbar"
            aria-label={t("insights.goal.title")}
            aria-valuemin={0}
            aria-valuemax={goal}
            aria-valuenow={Math.min(today, goal)}
            aria-valuetext={progress}
            className="h-2 overflow-hidden rounded-[4px] bg-wash"
          >
            <div
              className="h-full rounded-e-[4px] bg-logo-primary"
              style={{ width: `${Math.min(100, (today / goal) * 100)}%` }}
            />
          </div>
        </div>
      )}
    </SettingsGroup>
  );
};
