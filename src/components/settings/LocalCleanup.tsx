import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

interface LocalCleanupProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Cleans up messy dictation with a small model on this computer. */
export const LocalCleanup: React.FC<LocalCleanupProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const enabled = getSetting("local_cleanup_enabled") ?? false;

    return (
      <ToggleSwitch
        checked={enabled}
        onChange={(nextEnabled) =>
          updateSetting("local_cleanup_enabled", nextEnabled)
        }
        isUpdating={isUpdating("local_cleanup_enabled")}
        label={t("settings.advanced.localCleanup.title")}
        description={t("settings.advanced.localCleanup.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      />
    );
  },
);
