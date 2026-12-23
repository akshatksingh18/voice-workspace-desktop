import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "../../hooks/useOsType";
import { useSettings } from "../../hooks/useSettings";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";

interface MuteWhileRecordingProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Leaves, turns down (Windows only) or mutes other sound while recording. */
export const MuteWhileRecording: React.FC<MuteWhileRecordingProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const canLower = useOsType() === "windows";

    const quiet = getSetting("mute_while_recording") ?? false;
    const lower = canLower && (getSetting("lower_while_recording") ?? false);

    const options = [
      { value: "off", label: t("settings.debug.muteWhileRecording.off") },
      ...(canLower
        ? [
            {
              value: "lower",
              label: t("settings.debug.muteWhileRecording.lower"),
            },
          ]
        : []),
      { value: "mute", label: t("settings.debug.muteWhileRecording.mute") },
    ];

    const choose = async (value: string) => {
      if (value !== "off") {
        await updateSetting("lower_while_recording", value === "lower");
      }
      await updateSetting("mute_while_recording", value !== "off");
    };

    return (
      <SettingContainer
        title={t("settings.debug.muteWhileRecording.label")}
        description={t("settings.debug.muteWhileRecording.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      >
        <Dropdown
          options={options}
          selectedValue={!quiet ? "off" : lower ? "lower" : "mute"}
          onSelect={(value) => void choose(value)}
          disabled={
            isUpdating("mute_while_recording") ||
            isUpdating("lower_while_recording")
          }
        />
      </SettingContainer>
    );
  },
);
