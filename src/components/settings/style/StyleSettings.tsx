import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { useSettings } from "../../../hooks/useSettings";
import { useOsType } from "../../../hooks/useOsType";
import type { AppStyles, DictationStyle } from "@/bindings";

export const APP_KINDS = ["personal", "work", "email", "other"] as const;
export const STYLES: DictationStyle[] = [
  "formal",
  "casual",
  "very_casual",
  "excited",
];

/**
 * Wispr Flow-style Styles: the app in front when dictation stops picks a kind
 * (personal messages, work messages, email or other), and each kind has its
 * own style.
 */
export const StyleSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const isWindows = useOsType() === "windows";
  const enabled = getSetting("app_styles_enabled") ?? false;
  const styles: AppStyles = getSetting("app_styles") ?? {};
  const busy = isUpdating("app_styles") || isUpdating("app_styles_enabled");

  const choose = (kind: (typeof APP_KINDS)[number], style: DictationStyle) =>
    updateSetting("app_styles", { ...styles, [kind]: style });

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <p className="px-1 text-sm text-ink-2">{t("style.intro")}</p>
      <SettingsGroup>
        <ToggleSwitch
          checked={enabled}
          onChange={(next) => updateSetting("app_styles_enabled", next)}
          isUpdating={isUpdating("app_styles_enabled")}
          disabled={!isWindows}
          label={t("style.toggle")}
          description={
            isWindows ? t("style.toggleDescription") : t("style.windowsOnly")
          }
          descriptionMode="inline"
          grouped
        />
      </SettingsGroup>
      {APP_KINDS.map((kind) => {
        const current = styles[kind] ?? "formal";
        return (
          <SettingsGroup
            key={kind}
            title={t(`style.kinds.${kind}.title`)}
            description={t(`style.kinds.${kind}.apps`)}
          >
            <div
              role="radiogroup"
              aria-label={t(`style.kinds.${kind}.title`)}
              className={`grid grid-cols-2 sm:grid-cols-4 gap-2 p-3 ${
                enabled ? "" : "opacity-60"
              }`}
            >
              {STYLES.map((style) => {
                const selected = current === style;
                return (
                  <button
                    key={style}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    disabled={busy}
                    onClick={() => choose(kind, style)}
                    className={`flex flex-col gap-1 rounded-lg border p-2 text-start transition-colors cursor-pointer disabled:cursor-not-allowed ${
                      selected
                        ? "border-logo-primary bg-logo-primary/10"
                        : "border-line hover:border-logo-primary/60"
                    }`}
                  >
                    <span className="text-sm font-medium">
                      {t(`style.styles.${style}.name`)}
                    </span>
                    <span className="text-xs text-ink-3">
                      {t(`style.styles.${style}.rule`)}
                    </span>
                    <span className="mt-1 rounded-md bg-wash px-2 py-1 text-xs">
                      {t(`style.styles.${style}.sample`)}
                    </span>
                  </button>
                );
              })}
            </div>
          </SettingsGroup>
        );
      })}
    </div>
  );
};
