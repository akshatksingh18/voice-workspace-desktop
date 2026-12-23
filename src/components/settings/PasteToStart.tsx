import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useOsType } from "../../hooks/useOsType";
import { useSettings } from "../../hooks/useSettings";

/** Pastes into the window the dictation started in (Windows only). */
export const PasteToStart: React.FC<{ grouped?: boolean }> = ({
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  if (useOsType() !== "windows") return null;
  return (
    <ToggleSwitch
      checked={getSetting("paste_to_start_enabled") ?? false}
      onChange={(enabled) => updateSetting("paste_to_start_enabled", enabled)}
      isUpdating={isUpdating("paste_to_start_enabled")}
      label={t("settings.advanced.pasteToStart.label")}
      description={t("settings.advanced.pasteToStart.description")}
      descriptionMode="tooltip"
      grouped={grouped}
    />
  );
};
