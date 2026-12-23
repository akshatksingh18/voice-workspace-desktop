import React, { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { Button } from "../../ui/Button";
import { commands, type UpdateCheck } from "@/bindings";
import { AppDataDirectory } from "../AppDataDirectory";
import { TextSize } from "../TextSize";
import { ThemeSelector } from "../ThemeSelector";
import { LogDirectory } from "../debug";

const SOURCE_URL = "https://github.com/akshatksingh18/voice-workspace-desktop";

export const AboutSettings: React.FC = () => {
  const { t } = useTranslation();
  const [version, setVersion] = useState("");
  const [update, setUpdate] = useState<UpdateCheck | null>(null);
  const [checking, setChecking] = useState(false);
  const [checkFailed, setCheckFailed] = useState(false);

  const checkForUpdate = async () => {
    setChecking(true);
    setCheckFailed(false);
    try {
      const result = await commands.checkForUpdate();
      if (result.status !== "ok") throw new Error(result.error);
      setUpdate(result.data);
    } catch (error) {
      console.error("Update check failed:", error);
      setUpdate(null);
      setCheckFailed(true);
    } finally {
      setChecking(false);
    }
  };

  useEffect(() => {
    const fetchVersion = async () => {
      try {
        const appVersion = await getVersion();
        setVersion(appVersion);
      } catch (error) {
        console.error("Failed to get app version:", error);
        setVersion("0.1.2");
      }
    };

    fetchVersion();
  }, []);

  return (
    <div className="max-w-3xl w-full mx-auto space-y-8">
      <SettingsGroup title={t("settings.about.title")}>
        <ThemeSelector descriptionMode="tooltip" grouped={true} />
        <TextSize grouped={true} />
        <SettingContainer
          title={t("settings.about.version.title")}
          description={t("settings.about.version.description")}
          grouped={true}
        >
          {/* eslint-disable-next-line i18next/no-literal-string */}
          <span className="text-sm font-mono">v{version}</span>
        </SettingContainer>

        <SettingContainer
          title={t("settings.about.sourceCode.title")}
          description={t("settings.about.sourceCode.description")}
          grouped={true}
        >
          <Button
            variant="secondary"
            size="md"
            onClick={() => openUrl(SOURCE_URL)}
          >
            {t("settings.about.sourceCode.button")}
          </Button>
        </SettingContainer>

        <SettingContainer
          title={t("settings.about.updates.title")}
          description={t("settings.about.updates.description")}
          grouped={true}
        >
          <div className="flex items-center gap-3">
            {update && (
              <span className="text-sm text-ink-2" role="status">
                {update.newer
                  ? t("settings.about.updates.available", {
                      version: update.latest,
                    })
                  : t("settings.about.updates.latest", {
                      version: update.current,
                    })}
              </span>
            )}
            {checkFailed && (
              <span className="text-sm text-ink-2" role="status">
                {t("settings.about.updates.failed")}
              </span>
            )}
            {update?.newer ? (
              <Button
                variant="primary"
                size="md"
                onClick={() => openUrl(update.url)}
              >
                {t("settings.about.updates.open")}
              </Button>
            ) : (
              <Button
                variant="secondary"
                size="md"
                onClick={checkForUpdate}
                disabled={checking}
              >
                {checking
                  ? t("settings.about.updates.checking")
                  : t("settings.about.updates.check")}
              </Button>
            )}
          </div>
        </SettingContainer>

        <AppDataDirectory descriptionMode="tooltip" grouped={true} />
        <LogDirectory grouped={true} />
      </SettingsGroup>

      <SettingsGroup title={t("settings.about.acknowledgments.title")}>
        <SettingContainer
          title={t("settings.about.acknowledgments.ggml.title")}
          description={t("settings.about.acknowledgments.ggml.description")}
          grouped={true}
          layout="stacked"
        >
          <div className="text-sm text-ink-3">
            {t("settings.about.acknowledgments.ggml.details")}
          </div>
        </SettingContainer>
        <SettingContainer
          title={t("settings.about.acknowledgments.handy.title")}
          description={t("settings.about.acknowledgments.handy.description")}
          grouped={true}
          layout="stacked"
        >
          <div className="text-sm text-ink-3">
            {t("settings.about.acknowledgments.handy.details")}
          </div>
        </SettingContainer>
      </SettingsGroup>
    </div>
  );
};
