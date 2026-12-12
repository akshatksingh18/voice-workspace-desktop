import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { CustomWords } from "../CustomWords";
import { WordReplacements } from "../WordReplacements";
import { Snippets } from "../Snippets";

/** The words the app should know and the fixes it applies, on one page. */
export const DictionarySettings: React.FC = () => {
  const { t } = useTranslation();
  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <p className="px-1 text-sm text-ink-2">{t("dictionary.intro")}</p>
      <SettingsGroup title={t("dictionary.wordsTitle")}>
        <CustomWords descriptionMode="inline" grouped />
      </SettingsGroup>
      <SettingsGroup title={t("dictionary.fixesTitle")}>
        <WordReplacements descriptionMode="inline" grouped />
      </SettingsGroup>
      <SettingsGroup title={t("dictionary.snippetsTitle")}>
        <Snippets descriptionMode="inline" grouped />
      </SettingsGroup>
    </div>
  );
};
