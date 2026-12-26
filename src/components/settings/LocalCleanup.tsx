import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { SettingContainer } from "../ui/SettingContainer";
import { Button } from "../ui/Button";
import { useRecheck } from "../../hooks/useRecheck";
import { useSettings } from "../../hooks/useSettings";
import { commands, type LocalCleanupStatus } from "@/bindings";

interface LocalCleanupProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

type Progress = { downloaded: number; total: number };

const megabytes = (bytes: number) => `${Math.round(bytes / 1_000_000)} MB`;

/** Cleans up messy dictation with a small model on this computer. */
export const LocalCleanup: React.FC<LocalCleanupProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const enabled = getSetting("local_cleanup_enabled") ?? false;
    const [status, setStatus] = useState<LocalCleanupStatus | null>(null);
    const [progress, setProgress] = useState<Progress | null>(null);
    const [error, setError] = useState<string | null>(null);
    // A download the user cancelled ends quietly, not as an error.
    const cancelled = useRef(false);

    const refresh = useCallback(async () => {
      setStatus((await commands.localCleanupStatus()) ?? null);
    }, []);

    useEffect(() => {
      refresh();
      const unlisten = listen<Progress>(
        "local-cleanup-download-progress",
        ({ payload }) => setProgress(payload),
      );
      return () => {
        unlisten.then((stop) => stop());
      };
    }, [refresh]);
    useRecheck(status?.downloading ?? false, refresh);

    const download = async () => {
      setError(null);
      cancelled.current = false;
      setProgress({ downloaded: 0, total: status?.download_bytes ?? 0 });
      setStatus((current) => current && { ...current, downloading: true });
      const result = await commands.downloadLocalCleanup();
      if (result?.status === "error" && !cancelled.current) {
        setError(result.error);
      }
      setProgress(null);
      await refresh();
    };

    const remove = async () => {
      setError(null);
      const result = await commands.removeLocalCleanup();
      if (result?.status === "error") setError(result.error);
      await refresh();
    };

    const percent =
      progress && progress.total > 0
        ? Math.floor((progress.downloaded / progress.total) * 100)
        : 0;

    let files: React.ReactNode = null;
    if (status?.downloading) {
      files = (
        <div className="flex items-center gap-2">
          <span className="text-sm tabular-nums">
            {t("settings.advanced.localCleanup.files.downloading", {
              percent,
            })}
          </span>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => {
              cancelled.current = true;
              commands.cancelLocalCleanupDownload();
            }}
          >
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
