import React from "react";
import { useTranslation } from "react-i18next";
import { megabytes, useModelDownload } from "../../hooks/useModelDownload";
import { useSettings } from "../../hooks/useSettings";
import { Button } from "../ui/Button";
import { SettingsGroup } from "../ui/SettingsGroup";
import { ShortcutKeys } from "./ShortcutKeys";
import { commands, type LocalModelStatus } from "@/bindings";

interface Feature {
  binding: string;
  suggested: string;
  /** Its texts under "commandsPage". */
  texts: string;
  /** It can do something before its model is there. */
  worksWithout?: boolean;
  model: Parameters<typeof useModelDownload<LocalModelStatus>>[0];
}

/** Questions about a part of the screen. */
export const SCREEN_QUESTIONS: Feature = {
  binding: "ask_screen",
  suggested: "alt+shift+a",
  texts: "screen",
  model: {
    progressEvent: "screen-question-download-progress",
    status: commands.screenQuestionStatus,
    download: commands.downloadScreenQuestionModel,
    cancel: commands.cancelScreenQuestionDownload,
    remove: commands.removeScreenQuestionModel,
  },
};

export const STEP_HELPER: Feature = {
  binding: "step_helper",
  suggested: "alt+shift+d",
  texts: "helper",
  worksWithout: true,
  model: {
    progressEvent: "step-helper-download-progress",
    status: commands.stepHelperModelStatus,
    download: commands.downloadStepHelperModel,
    cancel: commands.cancelStepHelperDownload,
    remove: commands.removeStepHelperModel,
  },
};

/** A feature with a model of its own, and its keys. */
export const ModelShortcut: React.FC<{ feature: Feature }> = ({ feature }) => {
  const { binding, suggested, texts, worksWithout, model } = feature;
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const { status, percent, error, download, cancel, remove } =
    useModelDownload(model);
  const text = (key: string, values?: Record<string, unknown>) =>
    t(`commandsPage.${texts}.${key}`, values ?? {});

  // Only where the app has the shortcut: Windows.
  if (!getSetting("bindings")?.[binding] || !status) return null;
  const size = megabytes(status.download_bytes);

  return (
    <SettingsGroup title={text("title")}>
      <div
        data-setting={t(`settings.general.shortcut.bindings.${binding}.name`)}
        className="px-6 py-5 text-sm"
      >
        <p className="font-medium">{text("headline")}</p>
        <p className="mt-0.5 max-w-prose text-[13px] leading-snug text-ink-2">
          {text("about")}
        </p>
        {(status.installed || worksWithout) && (
          <ShortcutKeys
            binding={binding}
            suggested={suggested}
            hint={(picked) => text(picked ? "keys" : "noKeys")}
          />
        )}
        {status.installed ? (
          <Button
            className="mt-3"
            variant="danger-ghost"
            size="sm"
            onClick={remove}
          >
            {text("remove")}
          </Button>
        ) : (
          <div className="mt-4 flex flex-wrap items-center gap-3">
            {status.downloading ? (
              <>
                <span className="tabular-nums">
                  {text("downloading", { percent })}
                </span>
                <Button variant="secondary" onClick={cancel}>
                  {text("cancel")}
                </Button>
              </>
            ) : (
              <Button onClick={download}>{text("download", { size })}</Button>
            )}
            <p className="min-w-60 max-w-[60ch] flex-1 text-[13px] leading-snug text-ink-2">
              {text("needsModel")}
            </p>
          </div>
        )}
        {error && (
          <p role="alert" className="mt-2 text-[13px] text-error">
            {error}
          </p>
        )}
      </div>
    </SettingsGroup>
  );
};
