import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import { useSettings } from "../../hooks/useSettings";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";

/** Moves the settings to another computer through a file. */
export const SettingsFile: React.FC = () => {
  const { t } = useTranslation();
  const { refreshSettings } = useSettings();
  const [busy, setBusy] = useState(false);

  const save = async () => {
    setBusy(true);
    const result = await commands.exportSettings();
    setBusy(false);
    if (result.status === "error") {
      console.error("Failed to save the settings:", result.error);
      toast.error(t("settings.advanced.settingsFile.saveFailed"));
    } else if (result.data) {
      toast.success(t("settings.advanced.settingsFile.saved"));
    }
  };

  const load = async () => {
    setBusy(true);
    const result = await commands.importSettings();
    setBusy(false);
    if (result.status === "error") {
      toast.error(t("settings.advanced.settingsFile.loadFailed"), {
        description: result.error,
      });
    } else if (result.data) {
      await refreshSettings();
      const { added, skipped } = result.data;
      toast.success(
        t("settings.advanced.settingsFile.loaded", { added, skipped }),
      );
    }
  };

  return (
    <SettingContainer
      title={t("settings.advanced.settingsFile.title")}
      description={t("settings.advanced.settingsFile.description")}
      descriptionMode="tooltip"
      grouped
    >
      <div className="flex gap-2">
        <Button variant="secondary" size="sm" disabled={busy} onClick={load}>
          {t("settings.advanced.settingsFile.load")}
        </Button>
        <Button variant="secondary" size="sm" disabled={busy} onClick={save}>
          {t("settings.advanced.settingsFile.save")}
        </Button>
      </div>
    </SettingContainer>
  );
};
