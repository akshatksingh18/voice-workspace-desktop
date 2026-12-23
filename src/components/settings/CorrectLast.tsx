import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useOsType } from "../../hooks/useOsType";
import { useSettings } from "../../hooks/useSettings";

/** Lets a new dictation correct the one just pasted (Windows only). */
export const CorrectLast: React.FC<{ grouped?: boolean }> = ({
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  if (useOsType() !== "windows") return null;
  const corrections = getSetting("spoken_corrections_enabled") ?? true;
  return (
    <ToggleSwitch
      checked={corrections && (getSetting("correct_last_enabled") ?? true)}
      onChange={(enabled) => updateSetting("correct_last_enabled", enabled)}
      disabled={!corrections}
      isUpdating={isUpdating("correct_last_enabled")}
      label={t("settings.advanced.correctLast.label")}
      description={t("settings.advanced.correctLast.description")}
      descriptionMode="tooltip"
      grouped={grouped}
    />
  );
};
