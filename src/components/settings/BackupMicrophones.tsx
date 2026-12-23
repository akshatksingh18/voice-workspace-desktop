import React from "react";
import { useTranslation } from "react-i18next";
import { Dropdown } from "../ui/Dropdown";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "../../hooks/useSettings";
import { isDefaultMicrophone } from "@/lib/utils/microphones";

// As many as the backend keeps.
const MAX_BACKUPS = 5;

/** The microphones to use, in order, while the chosen one is not connected. */
export const BackupMicrophones: React.FC<{ grouped?: boolean }> = ({
  grouped = false,
}) => {
  const { t } = useTranslation();
  const {
    getSetting,
    updateSetting,
    isUpdating,
    audioDevices,
    refreshAudioDevices,
  } = useSettings();
  const selected = getSetting("selected_microphone");
  const backups = getSetting("backup_microphones") ?? [];
  // The system default always works, so it needs no backup.
  if (isDefaultMicrophone(selected)) return null;

  const connected = audioDevices.map((device) => device.name);
  const available = connected.filter(
    (name) =>
      !isDefaultMicrophone(name) &&
      name !== selected &&
      !backups.includes(name),
  );
  const busy = isUpdating("backup_microphones");

  return (
    <>
      <SettingContainer
        title={t("settings.sound.backupMicrophones.title")}
        description={t("settings.sound.backupMicrophones.description")}
        descriptionMode="tooltip"
        grouped={grouped}
      >
        <Dropdown
          options={available.map((name) => ({ value: name, label: name }))}
          selectedValue={null}
          onSelect={(name) =>
            updateSetting("backup_microphones", [...backups, name])
          }
          placeholder={
            available.length > 0
              ? t("settings.sound.backupMicrophones.add")
              : t("settings.sound.backupMicrophones.none")
          }
          disabled={
            busy || available.length === 0 || backups.length >= MAX_BACKUPS
          }
          onOpen={refreshAudioDevices}
        />
      </SettingContainer>
      {backups.length > 0 && (
        <ol
          className="px-4 p-2 space-y-1"
          aria-label={t("settings.sound.backupMicrophones.title")}
        >
          {backups.map((name, index) => (
            <li
              key={name}
              className="flex items-center justify-between gap-2 text-sm"
            >
              <span className="min-w-0 break-words">
                {index + 1}. {name}
                {!connected.includes(name) && (
                  <span className="text-ink-3">
                    {" "}
                    {t("settings.sound.microphone.notConnectedTag")}
                  </span>
                )}
              </span>
              <Button
                onClick={() =>
                  updateSetting(
                    "backup_microphones",
                    backups.filter((backup) => backup !== name),
                  )
                }
                disabled={busy}
                variant="secondary"
                size="sm"
                aria-label={t("settings.sound.backupMicrophones.removeLabel", {
                  name,
                })}
              >
                {t("settings.sound.backupMicrophones.remove")}
              </Button>
            </li>
          ))}
        </ol>
      )}
    </>
  );
};
