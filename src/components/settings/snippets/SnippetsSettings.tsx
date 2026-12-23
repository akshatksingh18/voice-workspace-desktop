import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ShortcutInput } from "../ShortcutInput";
import { Snippets } from "../Snippets";

/** Saved text that a spoken cue writes out. */
export const SnippetsSettings: React.FC = () => {
  const { t } = useTranslation();
  return (
    <div className="mx-auto w-full max-w-4xl space-y-6">
      <SettingsGroup title={t("dictionary.snippetsTitle")}>
        <Snippets descriptionMode="inline" grouped />
        <ShortcutInput shortcutId="add_snippet" grouped />
      </SettingsGroup>
    </div>
  );
};
