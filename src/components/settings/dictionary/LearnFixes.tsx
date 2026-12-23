import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { Button } from "../../ui/Button";
import { useSettings } from "../../../hooks/useSettings";
import { useOsType } from "../../../hooks/useOsType";
import { waitingWords } from "./customWords";

/**
 * Names from other apps: those in the box being typed in, used at once, and
 * those the user corrected, waiting to be added or dismissed.
 */
export const LearnFixes: React.FC = () => {
  const { t } = useTranslation();
  const { settings, getSetting, updateSetting, isUpdating, refreshSettings } =
    useSettings();
  const supported = useOsType() === "windows";
  const [busy, setBusy] = useState(false);
  const waiting = waitingWords(
    settings?.suggested_words,
    settings?.custom_words,
  );

  const answer = async (word: string, add: boolean) => {
    setBusy(true);
    try {
      const result = await commands.answerSuggestedWord(word, add);
      if (result.status === "error") throw new Error(result.error);
      await refreshSettings();
      if (add) toast.success(t("settings.history.wordAdded", { word }));
    } catch (error) {
      console.error("Failed to answer a suggested word:", error);
      toast.error(t("dictionary.learn.error"));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <ToggleSwitch
        checked={getSetting("box_names_enabled") ?? false}
        onChange={(next) => updateSetting("box_names_enabled", next)}
        isUpdating={isUpdating("box_names_enabled")}
        disabled={!supported}
        label={t("dictionary.boxNames.toggle")}
        description={
          supported
            ? t("dictionary.boxNames.description")
            : t("dictionary.learn.unsupported")
        }
        descriptionMode="inline"
        grouped
      />
      <ToggleSwitch
        checked={getSetting("learn_fixes_enabled") ?? false}
        onChange={(next) => updateSetting("learn_fixes_enabled", next)}
        isUpdating={isUpdating("learn_fixes_enabled")}
        disabled={!supported}
        label={t("dictionary.learn.toggle")}
        description={
          supported
            ? t("dictionary.learn.description")
            : t("dictionary.learn.unsupported")
        }
        descriptionMode="inline"
        grouped
      />
      {waiting.length > 0 && (
        <ul
          className="divide-y divide-line"
          aria-label={t("dictionary.learn.waiting")}
        >
          {waiting.map(({ word, heard }) => (
            <li
              key={word}
              className="flex flex-wrap items-center gap-2 px-4 py-2 text-sm"
            >
              <span className="min-w-0 flex-1 break-words">
                {t("dictionary.learn.fixed", { word, heard })}
              </span>
              <Button
                onClick={() => answer(word, true)}
                disabled={busy}
                variant="secondary"
                size="sm"
              >
                {t("settings.history.addWord", { word })}
              </Button>
              <Button
                onClick={() => answer(word, false)}
                disabled={busy}
                variant="ghost"
                size="sm"
                aria-label={t("dictionary.learn.dismissLabel", { word })}
              >
                {t("dictionary.learn.dismiss")}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
};
