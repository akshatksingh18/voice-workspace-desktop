import React from "react";
import { useTranslation } from "react-i18next";
import { useSettings } from "../../hooks/useSettings";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";

const SECONDS = [0, 3, 5, 10, 20, 60];

/** Ends a recording left running once nobody has spoken for a while. */
export const SilenceStop: React.FC<{ grouped?: boolean }> = ({
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  // Without voice detection every sound counts as speech.
  const canHear = getSetting("vad_enabled") ?? true;
  return (
    <SettingContainer
      title={t("settings.general.silenceStop.title")}
      description={
        canHear
          ? t("settings.general.silenceStop.description")
          : t("settings.general.silenceStop.needsVad")
      }
      descriptionMode="tooltip"
      grouped={grouped}
      disabled={!canHear}
    >
      <Dropdown
        options={SECONDS.map((seconds) => ({
          value: String(seconds),
          label:
            seconds === 0
              ? t("settings.general.silenceStop.off")
              : t("settings.general.silenceStop.after", { count: seconds }),
        }))}
        selectedValue={String(getSetting("silence_stop_seconds") ?? 0)}
        onSelect={(value) =>
          updateSetting("silence_stop_seconds", Number(value))
        }
        disabled={!canHear || isUpdating("silence_stop_seconds")}
      />
    </SettingContainer>
  );
};
