import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useRecheck } from "./useRecheck";

type Status = { downloading: boolean; download_bytes: number };
type Done = { status: "ok" } | { status: "error"; error: string };
type Progress = { downloaded: number; total: number };

/** The commands of one opt-in download; define them outside the component. */
interface Source<S extends Status> {
  progressEvent: string;
  status: () => Promise<S>;
  download: () => Promise<Done>;
  cancel: () => Promise<unknown>;
  remove: () => Promise<Done>;
  /** Something else must be there first, so ask again until it is. */
  waits?: (status: S) => boolean;
}

export const megabytes = (bytes: number) =>
  `${Math.round(bytes / 1_000_000)} MB`;

/** A model that is downloaded only on a click, then removable. */
export const useModelDownload = <S extends Status>(source: Source<S>) => {
  const [status, setStatus] = useState<S | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);
  // A download the user cancelled ends quietly, not as an error.
  const cancelled = useRef(false);

  const refresh = useCallback(async () => {
    setStatus((await source.status()) ?? null);
  }, [source]);

  useEffect(() => {
    refresh();
    const unlisten = listen<Progress>(source.progressEvent, ({ payload }) =>
      setProgress(payload),
    );
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [refresh, source]);
  useRecheck(
    status !== null && (status.downloading || !!source.waits?.(status)),
    refresh,
  );

  const download = async () => {
    setError(null);
    cancelled.current = false;
    setProgress({ downloaded: 0, total: status?.download_bytes ?? 0 });
    setStatus((current) => current && { ...current, downloading: true });
    const result = await source.download();
    if (result?.status === "error" && !cancelled.current) {
      setError(result.error);
    }
    setProgress(null);
    await refresh();
  };

  const cancel = () => {
    cancelled.current = true;
    source.cancel();
  };

  const remove = async () => {
    setError(null);
    const result = await source.remove();
    if (result?.status === "error") setError(result.error);
    await refresh();
  };

  const percent =
    progress && progress.total > 0
      ? Math.floor((progress.downloaded / progress.total) * 100)
      : 0;

  return { status, percent, error, download, cancel, remove };
};
