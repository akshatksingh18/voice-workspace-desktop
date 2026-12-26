/** The start card's speakers row: download the speaker model once, then
 *  switch telling the voices in "Others" apart on or off. */
import React, { useCallback, useEffect, useRef, useState } from "react";
import { Users } from "lucide-react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { commands, type SpeakerModelStatus } from "@/bindings";
import { useRecheck } from "../../hooks/useRecheck";
import { useSettings } from "../../hooks/useSettings";
import { Button } from "../ui/Button";
import { Switch } from "../ui/Switch";

type Progress = { downloaded: number; total: number };

const megabytes = (bytes: number) => Math.round(bytes / 1_000_000);

export const SpeakerModel: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const enabled = getSetting("meeting_speakers_enabled") ?? true;
  const [status, setStatus] = useState<SpeakerModelStatus | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);
  // A download the user cancelled ends quietly, not as an error.
  const cancelled = useRef(false);

  const refresh = useCallback(async () => {
    try {
      setStatus((await commands.speakerModelStatus()) ?? null);
    } catch (failure) {
      console.error("Speaker model status failed:", failure);
    }
  }, []);

  useEffect(() => {
    refresh();
    const unlisten = listen<Progress>(
      "speaker-model-download-progress",
      ({ payload }) => setProgress(payload),
    );
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [refresh]);
  useRecheck(status?.downloading ?? false, refresh);

  if (!status) return null;

  const download = async () => {
    setError(null);
    cancelled.current = false;
    setProgress({ downloaded: 0, total: status.download_bytes });
    setStatus({ ...status, downloading: true });
    const result = await commands.downloadSpeakerModel();
    if (result?.status === "error" && !cancelled.current) {
      setError(result.error);
    }
    setProgress(null);
    await refresh();
  };

  const remove = async () => {
    setError(null);
    const result = await commands.removeSpeakerModel();
    if (result?.status === "error") setError(result.error);
    await refresh();
  };

  const total = progress?.total || status.download_bytes;
  const done = progress?.downloaded ?? 0;
  let detail: string;
  let action: React.ReactNode;
  if (status.downloading) {
    detail = t("meetings.speakers.downloading", {
      done: megabytes(done),
      total: megabytes(total),
    });
    action = (
      <Button
        variant="secondary"
        size="sm"
        onClick={() => {
          cancelled.current = true;
          commands.cancelSpeakerModelDownload();
        }}
      >
        {t("meetings.speakers.cancel")}
      </Button>
    );
  } else if (status.installed) {
    detail = t("meetings.speakers.installed");
    action = (
      <span className="flex items-center gap-2">
        <Button variant="danger-ghost" size="sm" onClick={remove}>
          {t("meetings.speakers.remove")}
        </Button>
        <Switch
          checked={enabled}
          onChange={(next) => updateSetting("meeting_speakers_enabled", next)}
          disabled={isUpdating("meeting_speakers_enabled")}
          ariaLabel={t("meetings.speakers.title")}
        />
      </span>
    );
  } else {
    detail = t("meetings.speakers.offer", {
      size: megabytes(status.download_bytes),
    });
    action = (
      <Button variant="secondary" size="sm" onClick={download}>
        {t("meetings.speakers.download", {
          size: megabytes(status.download_bytes),
        })}
      </Button>
    );
  }

  return (
    <div className="flex flex-wrap items-center gap-x-2.5 gap-y-2 rounded-lg border border-line-strong px-3 py-2">
      <span className="text-ink-2" aria-hidden="true">
        <Users className="h-4 w-4" />
      </span>
      <span className="flex min-w-0 flex-[1_1_11rem] flex-col">
        <span className="text-sm font-medium">
          {t("meetings.speakers.title")}
        </span>
        <span className="text-xs text-ink-3">{detail}</span>
        {status.downloading && (
          <span
            role="progressbar"
            aria-label={t("meetings.speakers.title")}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={total > 0 ? Math.floor((done / total) * 100) : 0}
            className="mt-1.5 block h-1 overflow-hidden rounded-full bg-line"
          >
            <span
              className="block h-full bg-logo-primary transition-[width]"
              style={{ width: `${total > 0 ? (done / total) * 100 : 0}%` }}
            />
          </span>
        )}
        {error && (
          <span role="alert" className="text-xs text-error">
            {error}
          </span>
        )}
      </span>
      <span className="shrink-0">{action}</span>
    </div>
  );
};
