import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { SettingContainer } from "../ui/SettingContainer";
import { Button } from "../ui/Button";
import { useRecheck } from "../../hooks/useRecheck";
import { commands, type VoiceEditModelStatus } from "@/bindings";

interface VoiceEditModelProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

type Progress = { downloaded: number; total: number };

const megabytes = (bytes: number) => `${Math.round(bytes / 1_000_000)} MB`;

/** The voice edit's model: downloaded only on a click, then removable. It
 *  runs on the llama.cpp that Local Cleanup Files installs. */
export const VoiceEditModel: React.FC<VoiceEditModelProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const [status, setStatus] = useState<VoiceEditModelStatus | null>(null);
    const [progress, setProgress] = useState<Progress | null>(null);
    const [error, setError] = useState<string | null>(null);
    // A download the user cancelled ends quietly, not as an error.
    const cancelled = useRef(false);

    const refresh = useCallback(async () => {
      setStatus((await commands.voiceEditModelStatus()) ?? null);
    }, []);

    useEffect(() => {
      refresh();
      const unlisten = listen<Progress>(
        "voice-edit-download-progress",
        ({ payload }) => setProgress(payload),
      );
      return () => {
        unlisten.then((stop) => stop());
      };
    }, [refresh]);
    // Also while Local Cleanup Files, the row above, are still missing.
    useRecheck(
      status !== null && (status.downloading || !status.llama_installed),
      refresh,
    );

    const download = async () => {
      setError(null);
      cancelled.current = false;
      setProgress({ downloaded: 0, total: status?.download_bytes ?? 0 });
      setStatus((current) => current && { ...current, downloading: true });
      const result = await commands.downloadVoiceEditModel();
      if (result?.status === "error" && !cancelled.current) {
        setError(result.error);
      }
      setProgress(null);
      await refresh();
    };

    const remove = async () => {
      setError(null);
      const result = await commands.removeVoiceEditModel();
      if (result?.status === "error") setError(result.error);
      await refresh();
    };

    const percent =
      progress && progress.total > 0
        ? Math.floor((progress.downloaded / progress.total) * 100)
        : 0;

    let control: React.ReactNode = null;
    if (status?.downloading) {
      control = (
        <div className="flex items-center gap-2">
          <span className="text-sm tabular-nums">
            {t("settings.advanced.voiceEdit.downloading", { percent })}
          </span>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => {
              cancelled.current = true;
              commands.cancelVoiceEditDownload();
            }}
          >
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
