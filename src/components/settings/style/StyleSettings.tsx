import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { useSettings } from "../../../hooks/useSettings";
import { useOsType } from "../../../hooks/useOsType";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import type {
  AppStyleApp,
  AppStyles,
  DictationStyle,
  StyleKind,
} from "@/bindings";

export const APP_KINDS = ["personal", "work", "email", "other"] as const;
export const STYLES: DictationStyle[] = [
  "formal",
  "casual",
  "very_casual",
  "excited",
];

// Same limits and cleaning as the backend's app_style.rs.
export const MAX_OWN_APPS = 50;
const MAX_APP_NAME = 60;

/** An app or site name as it is matched: no folder, no `.exe`, lowercase. */
export const normalizeAppName = (name: string) => {
  const base = name.trim().split(/[\\/]/).pop() ?? "";
  const lower = base.split(/\s+/).filter(Boolean).join(" ").toLowerCase();
  return (lower.endsWith(".exe") ? lower.slice(0, -4) : lower)
    .trimEnd()
    .slice(0, MAX_APP_NAME);
};

/** Fitting a paste to the text at the cursor, and the apps it never reads. */
const CursorTextGroup: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const supported = useOsType() === "windows";
  const saved = (getSetting("cursor_text_excluded_apps") ?? []).join(", ");
  const [draft, setDraft] = useState<string | null>(null);

  const saveExcluded = () => {
    if (draft === null) return;
    const names = draft.split(",").map(normalizeAppName).filter(Boolean);
    setDraft(null);
    if (names.join(", ") !== saved)
      updateSetting("cursor_text_excluded_apps", [...new Set(names)]);
  };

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
        <label className="flex flex-wrap items-center gap-2 px-4 py-3 text-sm">
          <span>{t("style.cursor.excluded")}</span>
          <Input
            type="text"
            className="min-w-56 flex-1"
            value={draft ?? saved}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={saveExcluded}
            onKeyDown={(e) => {
              if (e.key === "Enter") saveExcluded();
            }}
            placeholder={t("style.cursor.excludedPlaceholder")}
            variant="compact"
            maxLength={2000}
          />
        </label>
      )}
    </SettingsGroup>
  );
};

/**
 * Wispr Flow-style Styles: the app in front when dictation stops picks a kind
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
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <p className="px-1 text-sm text-ink-2">{t("style.intro")}</p>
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
      <CursorTextGroup />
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
          <ul className="space-y-1 px-4 pb-3">
            {ownApps.map((app) => (
              <li
                key={app.name}
                className="flex items-center justify-between gap-2 text-sm"
              >
                <span>
                  <span className="font-medium">{app.name}</span>
                  <span className="ms-2 text-ink-3">
                    {t(`style.kinds.${app.kind}.title`)}
                  </span>
                </span>
                <Button
                  onClick={() =>
                    updateSetting(
                      "app_style_apps",
                      ownApps.filter((other) => other.name !== app.name),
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
      {APP_KINDS.map((kind) => {
        const current = styles[kind] ?? "formal";
        return (
          <SettingsGroup
            key={kind}
            title={t(`style.kinds.${kind}.title`)}
            description={kindDescription(kind)}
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
