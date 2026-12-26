import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "../../hooks/useOsType";
import { useSettings } from "../../hooks/useSettings";
import { SettingsGroup } from "../ui/SettingsGroup";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { CommandFolders } from "./CommandFolders";
import { ModelShortcut, SCREEN_QUESTIONS, STEP_HELPER } from "./ModelShortcut";
import { ShortcutKeys } from "./ShortcutKeys";
import { TimerRows } from "./TimerRows";

const BINDING = "voice_command";

const PHRASES = [
  "apps",
  "sites",
  "files",
  "lists",
  "reminders",
  "timers",
  "volume",
  "media",
  "songs",
  "time",
  "window",
  "help",
];

/** Spoken commands: their keys, and what can be said. */
export const CommandsPage: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const osType = useOsType();
  const toggles = getSetting("shortcut_activation") === "toggle";

  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
      <section
        data-setting={t(`settings.general.shortcut.bindings.${BINDING}.name`)}
        className="rounded-panel bg-hero px-6 pb-5 pt-5"
      >
        <h2 className="font-title text-[25px] leading-tight text-balance">
          {t("commandsPage.headline")}
        </h2>
        <ShortcutKeys
          binding={BINDING}
          suggested="alt+shift+c"
          hint={(picked) =>
            t(
              !picked
                ? "commandsPage.noKeys"
                : toggles
                  ? "commandsPage.press"
                  : "commandsPage.hold",
            )
          }
        />
      </section>

      {osType === "windows" && (
        <SettingsGroup>
          <ToggleSwitch
            checked={getSetting("wake_phrase_enabled") ?? false}
            onChange={(on) => updateSetting("wake_phrase_enabled", on)}
            isUpdating={isUpdating("wake_phrase_enabled")}
            label={t("commandsPage.wake.label")}
            description={t("commandsPage.wake.about")}
            descriptionMode="inline"
            grouped
          />
          <ToggleSwitch
            checked={getSetting("notch_enabled") ?? true}
            onChange={(on) => updateSetting("notch_enabled", on)}
            isUpdating={isUpdating("notch_enabled")}
            label={t("commandsPage.notch.label")}
            description={t("commandsPage.notch.about")}
            descriptionMode="inline"
            grouped
          />
        </SettingsGroup>
      )}

      <TimerRows />

      <SettingsGroup title={t("commandsPage.say.title")}>
        <ul className="grid grid-cols-2 gap-x-8 gap-y-5 px-6 py-5 max-[700px]:grid-cols-1">
          {PHRASES.map((id) => (
            <li key={id} className="text-sm leading-snug">
              <p className="font-medium">{t(`commandsPage.say.${id}.say`)}</p>
              <p className="mt-0.5 text-[13px] text-ink-2">
                {t(`commandsPage.say.${id}.does`)}
              </p>
            </li>
          ))}
        </ul>
        <p className="px-6 py-3 text-[13px] leading-snug text-ink-2">
          {t(
            getSetting("overlay_style") === "none"
              ? "commandsPage.barOff"
              : "commandsPage.notUnderstood",
          )}
        </p>
      </SettingsGroup>

      <ModelShortcut feature={SCREEN_QUESTIONS} />
      <ModelShortcut feature={STEP_HELPER} />

      <CommandFolders />
    </div>
  );
};
