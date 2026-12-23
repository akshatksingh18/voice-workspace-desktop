import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

/** "Send it" at the end of a dictation presses the Auto Submit key. */
export const SpokenSend: React.FC<{ grouped?: boolean }> = ({
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  return (
    <ToggleSwitch
      checked={getSetting("spoken_send_enabled") ?? false}
      onChange={(enabled) => updateSetting("spoken_send_enabled", enabled)}
      isUpdating={isUpdating("spoken_send_enabled")}
      label={t("settings.advanced.spokenSend.label")}
      description={t("settings.advanced.spokenSend.description")}
      descriptionMode="tooltip"
      grouped={grouped}
    />
  );
};
