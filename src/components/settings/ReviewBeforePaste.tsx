import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useOsType } from "../../hooks/useOsType";
import { useSettings } from "../../hooks/useSettings";

/** Shows a dictation on a card before it is pasted (Windows only). */
export const ReviewBeforePaste: React.FC<{ grouped?: boolean }> = ({
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  // The card is part of the bar.
  if (useOsType() !== "windows" || getSetting("overlay_style") === "none")
    return null;
  return (
    <ToggleSwitch
      checked={getSetting("review_before_paste") ?? false}
      onChange={(enabled) => updateSetting("review_before_paste", enabled)}
      isUpdating={isUpdating("review_before_paste")}
      label={t("settings.advanced.reviewBeforePaste.label")}
      description={t("settings.advanced.reviewBeforePaste.description")}
      descriptionMode="tooltip"
      grouped={grouped}
    />
  );
};
