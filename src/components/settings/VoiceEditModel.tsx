import React from "react";
import { useTranslation } from "react-i18next";
import { SettingContainer } from "../ui/SettingContainer";
import { Button } from "../ui/Button";
import { megabytes, useModelDownload } from "../../hooks/useModelDownload";
import { commands, type VoiceEditModelStatus } from "@/bindings";

interface VoiceEditModelProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

const MODEL = {
  progressEvent: "voice-edit-download-progress",
  status: commands.voiceEditModelStatus,
  download: commands.downloadVoiceEditModel,
  cancel: commands.cancelVoiceEditDownload,
  remove: commands.removeVoiceEditModel,
  // Also while Local Cleanup Files, the row above, are still missing.
  waits: (status: VoiceEditModelStatus) => !status.llama_installed,
};

/** The voice edit's model: downloaded only on a click, then removable. It
 *  runs on the llama.cpp that Local Cleanup Files installs. */
export const VoiceEditModel: React.FC<VoiceEditModelProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { status, percent, error, download, cancel, remove } =
      useModelDownload(MODEL);

    let control: React.ReactNode = null;
    if (status?.downloading) {
      control = (
        <div className="flex items-center gap-2">
          <span className="text-sm tabular-nums">
            {t("settings.advanced.voiceEdit.downloading", { percent })}
          </span>
          <Button variant="secondary" size="sm" onClick={cancel}>
            {t("settings.advanced.voiceEdit.cancel")}
          </Button>
        </div>
      );
    } else if (status?.installed) {
      control = (
        <div className="flex items-center gap-2">
          <span className="text-sm">
            {status.llama_installed
              ? t("settings.advanced.voiceEdit.installed")
              : t("settings.advanced.voiceEdit.needsLlama")}
          </span>
          <Button variant="danger-ghost" size="sm" onClick={remove}>
            {t("settings.advanced.voiceEdit.remove")}
          </Button>
        </div>
      );
    } else if (status && !status.llama_installed) {
      control = (
        <span className="text-sm text-ink-2">
          {t("settings.advanced.voiceEdit.needsLlama")}
        </span>
      );
    } else if (status) {
      control = (
        <Button variant="secondary" size="sm" onClick={download}>
          {t("settings.advanced.voiceEdit.download", {
            size: megabytes(status.download_bytes),
          })}
        </Button>
      );
    }

    return (
      <SettingContainer
        title={t("settings.advanced.voiceEdit.title")}
        description={t("settings.advanced.voiceEdit.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      >
        <div className="flex flex-col items-end gap-1">
          {control}
          {error && (
            <span role="alert" className="text-xs text-error">
              {error}
            </span>
          )}
        </div>
      </SettingContainer>
    );
  },
);
