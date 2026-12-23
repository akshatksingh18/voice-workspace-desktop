import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { Button } from "../../ui/Button";
import { useSettings } from "../../../hooks/useSettings";
import { ShortcutInput } from "../ShortcutInput";
import { CustomWords } from "../CustomWords";
import { WordReplacements } from "../WordReplacements";
import { Snippets } from "../Snippets";
import { LearnFixes } from "./LearnFixes";

/** The words the app should know and the fixes it applies, on one page. */
export const DictionarySettings: React.FC = () => {
  const { t } = useTranslation();
  const { refreshSettings } = useSettings();
  const [busy, setBusy] = useState(false);

  const exportDictionary = async () => {
    setBusy(true);
    try {
      const result = await commands.exportDictionary();
      if (result.status === "error") throw new Error(result.error);
      if (result.data) toast.success(t("dictionary.exported"));
    } catch (error) {
      console.error("Failed to export the dictionary:", error);
      toast.error(t("dictionary.exportError"));
    } finally {
      setBusy(false);
    }
  };

  const importDictionary = async () => {
    setBusy(true);
    try {
      const result = await commands.importDictionary();
      if (result.status === "error") {
        toast.error(result.error);
        return;
      }
      if (!result.data) return;
      await refreshSettings();
      const { words, rules, snippets, apps, skipped } = result.data;
      toast.success(
        t("dictionary.imported", {
          words,
          rules,
          snippets,
          apps,
          skipped,
        }),
      );
    } catch (error) {
      console.error("Failed to import the dictionary:", error);
      toast.error(t("dictionary.importError"));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <div className="flex items-start justify-between gap-4 px-1">
        <p className="text-sm text-ink-2">{t("dictionary.intro")}</p>
        <div className="flex shrink-0 gap-2">
          <Button
            onClick={importDictionary}
            disabled={busy}
            variant="secondary"
            size="sm"
            title={t("dictionary.importHint")}
          >
            {t("dictionary.import")}
          </Button>
          <Button
            onClick={exportDictionary}
            disabled={busy}
            variant="secondary"
            size="sm"
            title={t("dictionary.exportHint")}
          >
            {t("dictionary.export")}
          </Button>
        </div>
      </div>
      <SettingsGroup title={t("dictionary.wordsTitle")}>
        <CustomWords descriptionMode="inline" grouped />
        <ShortcutInput shortcutId="add_word" grouped />
        <LearnFixes />
      </SettingsGroup>
      <SettingsGroup title={t("dictionary.fixesTitle")}>
        <WordReplacements descriptionMode="inline" grouped />
      </SettingsGroup>
      <SettingsGroup title={t("dictionary.snippetsTitle")}>
        <Snippets descriptionMode="inline" grouped />
        <ShortcutInput shortcutId="add_snippet" grouped />
      </SettingsGroup>
    </div>
  );
};
