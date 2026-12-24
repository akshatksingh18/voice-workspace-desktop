import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useSettings } from "../../hooks/useSettings";
import { Input } from "../ui/Input";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import { removeFromList } from "@/stores/removeFromList";
import { parseCustomWords } from "./dictionary/customWords";

interface CustomWordsProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

// Above this many words a filter box appears.
const FILTER_FROM = 20;

export const CustomWords: React.FC<CustomWordsProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const [newWord, setNewWord] = useState("");
    const [filter, setFilter] = useState("");
    const customWords = getSetting("custom_words") || [];
    // Several words can be typed at once, separated by commas.
    const parsed = parseCustomWords(newWord, customWords);
    const canAdd =
      !isUpdating("custom_words") &&
      parsed.words.length + parsed.skipped.length > 0;

    const handleAddWord = () => {
      if (!canAdd) return;
      const { words, skipped } = parsed;
      if (words.length === 0) {
        toast.error(
          t("settings.advanced.customWords.duplicate", {
            word: skipped.join(", "),
          }),
        );
        return;
      }
      updateSetting("custom_words", [...customWords, ...words]);
      setNewWord("");
      if (words.length > 1 || skipped.length > 0) {
        toast.success(
          t("settings.advanced.customWords.added", {
            count: words.length,
            skipped: skipped.length,
          }),
        );
      }
    };

    const needle = filter.trim().toLowerCase();
    const shown = needle
      ? customWords.filter((word) => word.toLowerCase().includes(needle))
      : customWords;

    const handleRemoveWord = (wordToRemove: string) => {
      void removeFromList(
        "custom_words",
        customWords.indexOf(wordToRemove),
        wordToRemove,
        (word) => word.toLowerCase(),
      );
    };

    const handleKeyPress = (e: React.KeyboardEvent) => {
      if (e.key === "Enter") {
        e.preventDefault();
        handleAddWord();
      }
    };

    return (
      <>
        <SettingContainer
          title={t("settings.advanced.customWords.title")}
          description={t("settings.advanced.customWords.description")}
          descriptionMode={descriptionMode}
          grouped={grouped}
        >
          <div className="flex items-center gap-2">
            <Input
              type="text"
              className="max-w-56"
              value={newWord}
              onChange={(e) => setNewWord(e.target.value)}
              onKeyDown={handleKeyPress}
              placeholder={t("settings.advanced.customWords.placeholder")}
              variant="compact"
              disabled={isUpdating("custom_words")}
            />
            <Button
              onClick={handleAddWord}
              disabled={!canAdd}
              variant="primary"
              size="md"
            >
              {t("settings.advanced.customWords.add")}
            </Button>
          </div>
        </SettingContainer>
        {customWords.length > 0 && (
          <div
            className={`px-4 p-2 ${grouped ? "" : "rounded-lg border border-line"} space-y-2`}
          >
            {customWords.length > FILTER_FROM && (
              <Input
                type="search"
                className="max-w-60"
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder={t("settings.advanced.customWords.filter", {
                  count: customWords.length,
                })}
                aria-label={t("settings.advanced.customWords.filter", {
                  count: customWords.length,
                })}
                variant="compact"
              />
            )}
            {shown.length === 0 && (
              <p className="text-sm text-ink-3">
                {t("settings.advanced.customWords.noMatch")}
              </p>
            )}
            <div className="flex flex-wrap gap-1">
              {shown.map((word) => (
                <Button
                  key={word}
                  onClick={() => handleRemoveWord(word)}
                  disabled={isUpdating("custom_words")}
                  variant="secondary"
                  size="sm"
                  className="inline-flex items-center gap-1 cursor-pointer"
                  aria-label={t("settings.advanced.customWords.remove", {
                    word,
                  })}
                >
                  <span>{word}</span>
                  <svg
                    className="w-3 h-3"
                    fill="none"
                    stroke="currentColor"
                    viewBox="0 0 24 24"
                  >
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth={2}
                      d="M6 18L18 6M6 6l12 12"
                    />
                  </svg>
                </Button>
              ))}
            </div>
          </div>
        )}
      </>
    );
  },
);
