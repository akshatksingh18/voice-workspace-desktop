import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

interface SpokenCorrectionsProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Keeps only the correction when you correct yourself mid-recording. */
export const SpokenCorrections: React.FC<SpokenCorrectionsProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const enabled = getSetting("spoken_corrections_enabled") ?? false;

    return (
      <ToggleSwitch
        checked={enabled}
        onChange={(nextEnabled) =>
          updateSetting("spoken_corrections_enabled", nextEnabled)
        }
        isUpdating={isUpdating("spoken_corrections_enabled")}
        label={t("settings.advanced.spokenCorrections.title")}
        description={t("settings.advanced.spokenCorrections.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      />
    );
  },
);
