import React from "react";
import { useTranslation } from "react-i18next";
import { megabytes, useModelDownload } from "../../hooks/useModelDownload";
import { useSettings } from "../../hooks/useSettings";
import { Button } from "../ui/Button";
import { SettingsGroup } from "../ui/SettingsGroup";
import { ShortcutKeys } from "./ShortcutKeys";
import { commands } from "@/bindings";

const BINDING = "ask_screen";

const MODEL = {
  progressEvent: "screen-question-download-progress",
  status: commands.screenQuestionStatus,
  download: commands.downloadScreenQuestionModel,
  cancel: commands.cancelScreenQuestionDownload,
  remove: commands.removeScreenQuestionModel,
};

/** Questions about a part of the screen: their model, then their keys. */
export const ScreenQuestions: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const { status, percent, error, download, cancel, remove } =
    useModelDownload(MODEL);

  // Only where the app has the shortcut: Windows.
  if (!getSetting("bindings")?.[BINDING] || !status) return null;
  const size = megabytes(status.download_bytes);

  return (
    <SettingsGroup title={t("commandsPage.screen.title")}>
      <div
        data-setting={t(`settings.general.shortcut.bindings.${BINDING}.name`)}
        className="px-6 py-5 text-sm"
      >
        <p className="font-medium">{t("commandsPage.screen.headline")}</p>
        <p className="mt-0.5 max-w-prose text-[13px] leading-snug text-ink-2">
          {t("commandsPage.screen.about")}
        </p>
        {status.installed ? (
          <>
            <ShortcutKeys
              binding={BINDING}
              suggested="alt+shift+a"
              hint={(picked) =>
                t(
                  picked
                    ? "commandsPage.screen.keys"
                    : "commandsPage.screen.noKeys",
                )
              }
            />
            <Button
              className="mt-3"
              variant="danger-ghost"
              size="sm"
              onClick={remove}
            >
              {t("commandsPage.screen.remove")}
            </Button>
          </>
        ) : (
          <div className="mt-4 flex flex-wrap items-center gap-3">
            {status.downloading ? (
              <>
                <span className="tabular-nums">
                  {t("commandsPage.screen.downloading", { percent })}
                </span>
                <Button variant="secondary" onClick={cancel}>
                  {t("commandsPage.screen.cancel")}
                </Button>
              </>
            ) : (
              <Button onClick={download}>
                {t("commandsPage.screen.download", { size })}
              </Button>
            )}
            <p className="min-w-60 max-w-[60ch] flex-1 text-[13px] leading-snug text-ink-2">
              {t("commandsPage.screen.needsModel")}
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
