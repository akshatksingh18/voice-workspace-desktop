import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { useSettings } from "../../../hooks/useSettings";
import { useOsType } from "../../../hooks/useOsType";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { AppNamesField, normalizeAppName } from "../AppNamesField";
import type {
  AppStyleApp,
  AppStyles,
  DictationStyle,
  StyleKind,
} from "@/bindings";
import { removeFromList } from "@/stores/removeFromList";

export const APP_KINDS = ["personal", "work", "email", "other"] as const;
export const STYLES: DictationStyle[] = [
  "formal",
  "casual",
  "very_casual",
  "excited",
];

// Same limits and cleaning as the backend's app_style.rs.
export const MAX_OWN_APPS = 50;

/** Fitting a paste to the text at the cursor, and the apps it never reads. */
const CursorTextGroup: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const supported = useOsType() === "windows";

  return (
    <SettingsGroup>
      <ToggleSwitch
        checked={getSetting("fit_cursor_text_enabled") ?? true}
        onChange={(next) => updateSetting("fit_cursor_text_enabled", next)}
        isUpdating={isUpdating("fit_cursor_text_enabled")}
        disabled={!supported}
        label={t("style.cursor.toggle")}
        description={
          supported
            ? t("style.cursor.description")
            : t("style.cursor.unsupported")
        }
        descriptionMode="inline"
        grouped
      />
      {supported && (
        <AppNamesField
          setting="cursor_text_excluded_apps"
          label={t("style.cursor.excluded")}
        />
      )}
    </SettingsGroup>
  );
};

/**
 * Styles: the app in front when dictation stops picks a kind
 * (personal messages, work messages, email or other), and each kind has its
 * own style.
 */
export const StyleSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const osType = useOsType();
  const supported = osType === "windows" || osType === "macos";
  const enabled = getSetting("app_styles_enabled") ?? false;
  const styles: AppStyles = getSetting("app_styles") ?? {};
  const busy = isUpdating("app_styles") || isUpdating("app_styles_enabled");
  const ownApps: AppStyleApp[] = getSetting("app_style_apps") ?? [];
  const [appName, setAppName] = useState("");
  const [appKind, setAppKind] = useState<StyleKind>("work");
  const cleanName = normalizeAppName(appName);
  const alreadyThere = ownApps.some((app) => app.name === cleanName);
  const canAddApp =
    cleanName.length > 0 &&
    !alreadyThere &&
    ownApps.length < MAX_OWN_APPS &&
    !isUpdating("app_style_apps");

  // Each kind lists its built-in apps, then the ones the user added to it.
  const kindDescription = (kind: StyleKind) => {
    const mine = ownApps.filter((app) => app.kind === kind);
    const builtIn = t(`style.kinds.${kind}.apps`);
    return mine.length === 0
      ? builtIn
      : `${builtIn} · ${t("style.own.yours", {
          names: mine.map((app) => app.name).join(", "),
        })}`;
  };

  const choose = (kind: (typeof APP_KINDS)[number], style: DictationStyle) =>
    updateSetting("app_styles", { ...styles, [kind]: style });

  const addApp = () => {
    if (!canAddApp) return;
    updateSetting("app_style_apps", [
      ...ownApps,
      { name: cleanName, kind: appKind },
    ]);
    setAppName("");
  };

  return (
    <div className="max-w-4xl w-full mx-auto space-y-6">
      <p className="max-w-prose text-sm text-ink-2">{t("style.intro")}</p>
      <SettingsGroup>
        <ToggleSwitch
          checked={enabled}
          onChange={(next) => updateSetting("app_styles_enabled", next)}
          isUpdating={isUpdating("app_styles_enabled")}
          disabled={!supported}
          label={t("style.toggle")}
          description={
            supported ? t("style.toggleDescription") : t("style.unsupported")
          }
          descriptionMode="inline"
          grouped
        />
      </SettingsGroup>
      <div
        className={`sheet divide-y divide-line ${enabled ? "" : "opacity-60"}`}
      >
        {APP_KINDS.map((kind) => {
          const current = styles[kind] ?? "formal";
          return (
            <section
              key={kind}
              className="grid gap-x-6 gap-y-3 px-4 py-4 min-[860px]:grid-cols-[13rem_minmax(0,1fr)]"
            >
              <div>
                <h2 className="font-display text-[16px] font-semibold leading-snug">
                  {t(`style.kinds.${kind}.title`)}
                </h2>
                <p className="mt-0.5 text-[13px] leading-snug text-ink-2">
                  {kindDescription(kind)}
                </p>
              </div>
              <div>
                <div
                  role="radiogroup"
                  aria-label={t(`style.kinds.${kind}.title`)}
                  className="grid grid-cols-4 rounded-lg border border-line-strong"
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
                        className={`cursor-pointer border-line-strong px-2 py-1.5 text-center text-sm transition-colors first:rounded-s-[4px] last:rounded-e-[4px] not-first:border-s focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary disabled:cursor-not-allowed ${
                          selected
                            ? "bg-background-ui font-semibold text-background"
                            : "hover:bg-wash"
                        }`}
                      >
                        {t(`style.styles.${style}.name`)}
                      </button>
                    );
                  })}
                </div>
                <p className="mt-2.5 rounded-lg bg-wash px-3 py-2 text-[15px] leading-snug">
                  {t(`style.styles.${current}.sample`)}
                </p>
                <p className="mt-1 ps-[15px] text-[13px] text-ink-2">
                  {t(`style.styles.${current}.rule`)}
                </p>
              </div>
            </section>
          );
        })}
      </div>
      <SettingsGroup
        title={t("style.own.title")}
        description={t("style.own.description")}
      >
        <div className="flex flex-wrap items-center gap-2 p-3">
          <Input
            type="text"
            className="max-w-56"
            value={appName}
            onChange={(e) => setAppName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                addApp();
              }
            }}
            placeholder={t("style.own.placeholder")}
            aria-label={t("style.own.nameLabel")}
            variant="compact"
            maxLength={200}
          />
          <select
            value={appKind}
            onChange={(e) => setAppKind(e.target.value as StyleKind)}
            aria-label={t("style.own.kindLabel")}
            className="rounded-md border border-line bg-wash px-2 py-1 text-sm"
          >
            {APP_KINDS.map((kind) => (
              <option key={kind} value={kind}>
                {t(`style.kinds.${kind}.title`)}
              </option>
            ))}
          </select>
          <Button
            onClick={addApp}
            disabled={!canAddApp}
            variant="primary"
            size="md"
          >
            {t("style.own.add")}
          </Button>
          {alreadyThere && (
            <span className="text-xs text-ink-3">
              {t("style.own.duplicate", { name: cleanName })}
            </span>
          )}
        </div>
        {ownApps.length > 0 && (
          <ul className="divide-y divide-line border-t border-line px-4">
            {ownApps.map((app) => (
              <li
                key={app.name}
                className="flex items-center justify-between gap-2 py-2 text-sm"
              >
                <span>
                  <span className="font-medium">{app.name}</span>
                  <span className="ms-2 text-ink-3">
                    {t(`style.kinds.${app.kind}.title`)}
                  </span>
                </span>
                <Button
                  onClick={() =>
                    void removeFromList(
                      "app_style_apps",
                      ownApps.indexOf(app),
                      app.name,
                      (other) => other.name,
                    )
                  }
                  disabled={isUpdating("app_style_apps")}
                  variant="secondary"
                  size="sm"
                  aria-label={t("style.own.remove", { name: app.name })}
                >
                  {t("style.own.removeShort")}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </SettingsGroup>
      <CursorTextGroup />
    </div>
  );
};
