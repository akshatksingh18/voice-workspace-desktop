import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { commands } from "@/bindings";
import { Button } from "../ui/Button";
import { SettingsGroup } from "../ui/SettingsGroup";

/** Where "find my resume" looks. */
export const CommandFolders: React.FC = () => {
  const { t } = useTranslation();
  const [folders, setFolders] = useState<string[] | null>(null);

  const read = () =>
    commands
      .commandFolders()
      .then(setFolders)
      .catch((error) => console.error("Could not read the folders:", error));
  useEffect(() => {
    void read();
  }, []);
  if (!folders) return null;

  const save = (list: string[]) =>
    commands
      .setCommandFolders(list)
      .catch((error) => console.error("Could not save the folders:", error))
      .then(read);
  const add = async () => {
    const folder = await open({ directory: true });
    if (folder && !folders.includes(folder)) await save([...folders, folder]);
  };

  return (
    <SettingsGroup
      title={t("commandsPage.folders.title")}
      description={t("commandsPage.folders.about")}
    >
      {folders.map((folder) => (
        <div key={folder} className="flex items-center gap-4 px-6 py-2.5">
          <span className="min-w-0 flex-1 text-sm [overflow-wrap:anywhere]">
            {folder}
          </span>
          <Button
            variant="ghost"
            aria-label={t("commandsPage.folders.removeOne", { folder })}
            onClick={() => save(folders.filter((other) => other !== folder))}
          >
            {t("commandsPage.folders.remove")}
          </Button>
        </div>
      ))}
      <div className="flex items-center gap-4 px-6 py-3">
        <p className="min-w-0 flex-1 text-[13px] text-ink-2">
          {folders.length === 0 && t("commandsPage.folders.none")}
        </p>
        <Button variant="secondary" onClick={add}>
          {t("commandsPage.folders.add")}
        </Button>
      </div>
    </SettingsGroup>
  );
};
