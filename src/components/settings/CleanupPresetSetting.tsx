import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Dropdown, type DropdownOption } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "../../hooks/useSettings";
import { commands } from "@/bindings";
import {
  presetOf,
  presetSwitches,
  type CleanupSwitches,
} from "./cleanupPreset";

interface CleanupPresetProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Raw, Light or Structured: sets the cleanup switches below it together. */
export const CleanupPresetSetting: React.FC<CleanupPresetProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const [installed, setInstalled] = useState(false);

    useEffect(() => {
      commands
        .localCleanupStatus()
        .then((status) => setInstalled(Boolean(status?.installed)))
        .catch(() => setInstalled(false));
    }, []);

    const switches: CleanupSwitches = {
      filler_word_removal_enabled:
        getSetting("filler_word_removal_enabled") ?? true,
      technical_formatting_enabled:
        getSetting("technical_formatting_enabled") ?? true,
      spoken_corrections_enabled:
        getSetting("spoken_corrections_enabled") ?? true,
      local_cleanup_enabled: getSetting("local_cleanup_enabled") ?? false,
      structured_paragraphs_enabled:
        getSetting("structured_paragraphs_enabled") ?? false,
    };
    const keys = Object.keys(switches) as (keyof CleanupSwitches)[];
    const preset = presetOf(switches, installed);
    const updating = keys.some((key) => isUpdating(key));

    const options: DropdownOption[] = [
      { value: "raw", label: t("settings.advanced.cleanupPreset.options.raw") },
      {
        value: "light",
        label: t("settings.advanced.cleanupPreset.options.light"),
      },
      {
        value: "structured",
        label: t("settings.advanced.cleanupPreset.options.structured"),
      },
    ];
    if (preset === "custom") {
      options.push({
        value: "custom",
        label: t("settings.advanced.cleanupPreset.options.custom"),
        disabled: true,
      });
    }

    const choose = async (value: string) => {
      if (value !== "raw" && value !== "light" && value !== "structured")
        return;
      const next = presetSwitches(value, installed);
      for (const key of keys) {
        if (switches[key] !== next[key]) await updateSetting(key, next[key]);
      }
    };

    return (
      <SettingContainer
        title={t("settings.advanced.cleanupPreset.title")}
        description={t("settings.advanced.cleanupPreset.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
        tooltipPosition="bottom"
      >
        <Dropdown
          options={options}
          selectedValue={preset}
          onSelect={choose}
          disabled={updating}
        />
      </SettingContainer>
    );
  },
);
