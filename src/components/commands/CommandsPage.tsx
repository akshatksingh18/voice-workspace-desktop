import React, { useRef } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useOsType } from "../../hooks/useOsType";
import { usePressAway } from "../../hooks/usePressAway";
import { useSettings } from "../../hooks/useSettings";
import { useShortcutCapture } from "../../hooks/useShortcutCapture";
import { formatKeyCombination } from "../../lib/utils/keyboard";
import { CapturedKeys, Keycaps, captureHintKey } from "../shared/Keycaps";
import { Button } from "../ui/Button";
import { SettingsGroup } from "../ui/SettingsGroup";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { CommandFolders } from "./CommandFolders";
import { TimerRows } from "./TimerRows";

const BINDING = "voice_command";
const SUGGESTED_KEYS = "alt+shift+c";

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
  "help",
];

/** The keys that start a spoken command: none until the user picks some. */
const CommandKeys: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateBinding, resetBinding } = useSettings();
  const osType = useOsType();
  const { capturing, partial, start, cancel } = useShortcutCapture(
    BINDING,
    osType,
    { escapeCancels: true },
  );
  const area = useRef<HTMLDivElement>(null);
  usePressAway(capturing, area, cancel);

  const keys = getSetting("bindings")?.[BINDING]?.current_binding ?? "";
  const toggles = getSetting("shortcut_activation") === "toggle";

  return (
    <div
      ref={area}
      className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-3"
    >
      {capturing ? (
        <CapturedKeys partial={partial} osType={osType} />
      ) : (
        keys && <Keycaps binding={keys} osType={osType} />
      )}
      <p
        role={capturing ? "status" : undefined}
        className="min-w-40 max-w-[44ch] flex-1 text-[13px] leading-snug text-ink-2"
      >
        {capturing
          ? t(captureHintKey(partial))
          : !keys
            ? t("commandsPage.noKeys")
            : t(toggles ? "commandsPage.press" : "commandsPage.hold")}
      </p>
      {!capturing && (
        <div className="flex w-full gap-2">
          {!keys && (
            <Button
              onClick={() =>
                updateBinding(BINDING, SUGGESTED_KEYS).catch((error) =>
                  toast.error(
                    t("settings.general.shortcut.errors.set", {
                      error: String(error),
                    }),
                  ),
                )
              }
            >
              {t("commandsPage.useKeys", {
                keys: formatKeyCombination(SUGGESTED_KEYS, osType),
              })}
            </Button>
          )}
          <Button variant="secondary" onClick={start}>
            {t(keys ? "commandsPage.changeKeys" : "commandsPage.otherKeys")}
          </Button>
          {keys && (
            <Button variant="ghost" onClick={() => resetBinding(BINDING)}>
              {t("commandsPage.removeKeys")}
            </Button>
          )}
        </div>
      )}
    </div>
  );
};

/** Spoken commands: their keys, and what can be said. */
export const CommandsPage: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const osType = useOsType();

  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
      <section
        data-setting={t(`settings.general.shortcut.bindings.${BINDING}.name`)}
        className="rounded-panel bg-hero px-6 pb-5 pt-5"
      >
        <h2 className="font-title text-[25px] leading-tight text-balance">
          {t("commandsPage.headline")}
        </h2>
        <CommandKeys />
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

      <CommandFolders />
    </div>
  );
};
