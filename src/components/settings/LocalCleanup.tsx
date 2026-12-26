import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { SettingContainer } from "../ui/SettingContainer";
import { Button } from "../ui/Button";
import { megabytes, useModelDownload } from "../../hooks/useModelDownload";
import { useSettings } from "../../hooks/useSettings";
import { commands } from "@/bindings";

interface LocalCleanupProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

const FILES = {
  progressEvent: "local-cleanup-download-progress",
  status: commands.localCleanupStatus,
  download: commands.downloadLocalCleanup,
  cancel: commands.cancelLocalCleanupDownload,
  remove: commands.removeLocalCleanup,
};

/** Cleans up messy dictation with a small model on this computer. */
export const LocalCleanup: React.FC<LocalCleanupProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const enabled = getSetting("local_cleanup_enabled") ?? false;
    const { status, percent, error, download, cancel, remove } =
      useModelDownload(FILES);

    let files: React.ReactNode = null;
    if (status?.downloading) {
      files = (
        <div className="flex items-center gap-2">
          <span className="text-sm tabular-nums">
            {t("settings.advanced.localCleanup.files.downloading", {
              percent,
            })}
          </span>
          <Button variant="secondary" size="sm" onClick={cancel}>
            {t("settings.advanced.localCleanup.files.cancel")}
          </Button>
        </div>
      );
    } else if (status?.installed) {
      files = (
        <div className="flex items-center gap-2">
          <span className="text-sm">
            {t("settings.advanced.localCleanup.files.installed")}
          </span>
          <Button variant="danger-ghost" size="sm" onClick={remove}>
            {t("settings.advanced.localCleanup.files.remove")}
          </Button>
        </div>
      );
    } else if (status?.supported) {
      files = (
        <Button variant="secondary" size="sm" onClick={download}>
          {t("settings.advanced.localCleanup.files.download", {
            size: megabytes(status.download_bytes),
          })}
        </Button>
      );
    }

    return (
      <>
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
        {files && (
          <SettingContainer
            title={t("settings.advanced.localCleanup.files.title")}
            description={t("settings.advanced.localCleanup.files.description")}
            descriptionMode={descriptionMode}
            grouped={grouped}
          >
            <div className="flex flex-col items-end gap-1">
              {files}
              {error && (
                <span role="alert" className="text-xs text-error">
                  {error}
                </span>
              )}
            </div>
          </SettingContainer>
        )}
      </>
    );
  },
);
