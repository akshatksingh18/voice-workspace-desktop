import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

interface StructuredParagraphsProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Structured cleanup: paragraphs where a long dictation moves to a new point. */
export const StructuredParagraphs: React.FC<StructuredParagraphsProps> =
  React.memo(({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const enabled = getSetting("structured_paragraphs_enabled") ?? false;

    return (
      <ToggleSwitch
        checked={enabled}
        onChange={(nextEnabled) =>
          updateSetting("structured_paragraphs_enabled", nextEnabled)
        }
        isUpdating={isUpdating("structured_paragraphs_enabled")}
        label={t("settings.advanced.structuredParagraphs.title")}
        description={t("settings.advanced.structuredParagraphs.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      />
    );
  });
