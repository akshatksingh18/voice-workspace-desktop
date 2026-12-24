import React from "react";
import { useTranslation } from "react-i18next";
import { type } from "@tauri-apps/plugin-os";
import { MicrophoneSelector } from "../MicrophoneSelector";
import { BackupMicrophones } from "../BackupMicrophones";
import { ChannelSelector } from "../ChannelSelector";
import { ShortcutInput } from "../ShortcutInput";
import { AppNamesField } from "../AppNamesField";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { OutputDeviceSelector } from "../OutputDeviceSelector";
import { ShortcutActivationSetting } from "../ShortcutActivation";
import { SilenceStop } from "../SilenceStop";
import { AudioFeedback } from "../AudioFeedback";
import { useSettings } from "../../../hooks/useSettings";
import { VolumeSlider } from "../VolumeSlider";
import { MuteWhileRecording } from "../MuteWhileRecording";
import { ModelSettingsCard } from "./ModelSettingsCard";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { PreferredLanguages } from "../PreferredLanguages";
import { ChineseScriptSetting } from "../ChineseScript";
import { isChinese } from "@/lib/utils/languageSuggestions";

export const GeneralSettings: React.FC = () => {
  const { t } = useTranslation();
  const { audioFeedbackEnabled, getSetting, updateSetting, isUpdating } =
    useSettings();
  const isLinux = type() === "linux";
  // Only for Chinese speakers, or anyone who already picked a script.
  const speaksChinese =
    (getSetting("spoken_languages") ?? []).some(isChinese) ||
    (getSetting("chinese_script") ?? "as_transcribed") !== "as_transcribed";
  // Only for Hindi speakers, or anyone who already turned it on.
  const romanHinglish = getSetting("roman_hinglish_enabled") ?? false;
  const speaksHindi =
    (getSetting("spoken_languages") ?? []).some(
      (code) => code === "hi" || code.startsWith("hi-"),
    ) || romanHinglish;
  return (
    <div className="max-w-3xl w-full mx-auto space-y-8">
      <SettingsGroup title={t("settings.general.title")}>
        <ShortcutInput shortcutId="transcribe" grouped={true} />
        <ShortcutInput shortcutId="transcribe_2" grouped={true} />
        <ShortcutActivationSetting descriptionMode="tooltip" grouped={true} />
        <SilenceStop grouped={true} />
        {/* Cancel shortcut remains hidden on Linux because of dynamic shortcut instability. */}
        {!isLinux && <ShortcutInput shortcutId="cancel" grouped={true} />}
        <ShortcutInput shortcutId="paste_last" grouped={true} />
        <ShortcutInput shortcutId="word_for_word" grouped={true} />
        <ShortcutInput shortcutId="quick_note" grouped={true} />
        <ShortcutInput shortcutId="mark_moment" grouped={true} />
        {/* The app in front is not known on Linux. */}
        {!isLinux && (
          <AppNamesField
            setting="shortcut_excluded_apps"
            label={t("settings.general.shortcutExcluded.label")}
            hint={t("settings.general.shortcutExcluded.hint")}
          />
        )}
      </SettingsGroup>
      <SettingsGroup title={t("settings.languages.title")}>
        <PreferredLanguages descriptionMode="tooltip" grouped={true} />
        {speaksChinese && (
          <ChineseScriptSetting descriptionMode="tooltip" grouped={true} />
        )}
      </SettingsGroup>
      <ModelSettingsCard />
      <SettingsGroup title={t("settings.voiceWorkspace.title")}>
        <ToggleSwitch
          checked={getSetting("prefer_batch_transcription") ?? false}
          onChange={(enabled) =>
            updateSetting("prefer_batch_transcription", enabled)
          }
          isUpdating={isUpdating("prefer_batch_transcription")}
          label={t("settings.voiceWorkspace.preferBatch.label")}
          description={t("settings.voiceWorkspace.preferBatch.description")}
          descriptionMode="inline"
          grouped={true}
        />
        {speaksHindi && (
          <ToggleSwitch
            checked={romanHinglish}
            onChange={(enabled) =>
              updateSetting("roman_hinglish_enabled", enabled)
            }
            isUpdating={isUpdating("roman_hinglish_enabled")}
            label={t("settings.voiceWorkspace.romanHinglish.label")}
            description={t("settings.voiceWorkspace.romanHinglish.description")}
            descriptionMode="inline"
            grouped={true}
          />
        )}
        <ToggleSwitch
          checked={getSetting("preload_model") ?? false}
          onChange={(enabled) => updateSetting("preload_model", enabled)}
          isUpdating={isUpdating("preload_model")}
          label={t("settings.voiceWorkspace.preloadModel.label")}
          description={t("settings.voiceWorkspace.preloadModel.description")}
          descriptionMode="inline"
          grouped={true}
        />
      </SettingsGroup>
      <SettingsGroup title={t("settings.sound.title")}>
        <MicrophoneSelector descriptionMode="tooltip" grouped={true} />
        <BackupMicrophones grouped={true} />
        <ChannelSelector descriptionMode="tooltip" grouped={true} />
        <MuteWhileRecording descriptionMode="tooltip" grouped={true} />
        <AudioFeedback descriptionMode="tooltip" grouped={true} />
        <OutputDeviceSelector
          descriptionMode="tooltip"
          grouped={true}
          disabled={!audioFeedbackEnabled}
        />
        <VolumeSlider disabled={!audioFeedbackEnabled} />
      </SettingsGroup>
    </div>
  );
};
