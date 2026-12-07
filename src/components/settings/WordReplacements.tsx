import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useSettings } from "../../hooks/useSettings";
import { Input } from "../ui/Input";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import type { WordReplacement } from "@/bindings";

interface WordReplacementsProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

const MAX_LENGTH = 80;

const tidy = (text: string) => text.replace(/\s+/g, " ").trim();

export const WordReplacements: React.FC<WordReplacementsProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const [from, setFrom] = useState("");
    const [to, setTo] = useState("");
    const rules: WordReplacement[] = getSetting("word_replacements") || [];
    const busy = isUpdating("word_replacements");
    const heard = tidy(from);
    const written = tidy(to);
    const canAdd =
      !busy &&
      heard.length > 0 &&
      heard.length <= MAX_LENGTH &&
      written.length <= MAX_LENGTH;

    const handleAdd = () => {
      if (!canAdd) return;
      const existing = rules.findIndex(
        (rule) => rule.from.toLowerCase() === heard.toLowerCase(),
      );
      if (existing >= 0) {
        toast.error(
          t("settings.advanced.wordReplacements.duplicate", { phrase: heard }),
        );
        return;
      }
      updateSetting("word_replacements", [
        ...rules,
        { from: heard, to: written },
      ]);
      setFrom("");
      setTo("");
    };

    const handleRemove = (index: number) => {
      updateSetting(
        "word_replacements",
        rules.filter((_, i) => i !== index),
      );
    };

    const handleKeyDown = (e: React.KeyboardEvent) => {
      if (e.key === "Enter") {
        e.preventDefault();
        handleAdd();
      }
    };

    return (
      <>
        <SettingContainer
          title={t("settings.advanced.wordReplacements.title")}
          description={t("settings.advanced.wordReplacements.description")}
          descriptionMode={descriptionMode}
          grouped={grouped}
          layout="stacked"
        >
          <div className="flex flex-wrap items-center gap-2">
            <Input
              type="text"
              className="max-w-40"
              value={from}
              onChange={(e) => setFrom(e.target.value)}
              onKeyDown={handleKeyDown}
              placeholder={t(
                "settings.advanced.wordReplacements.fromPlaceholder",
              )}
              aria-label={t("settings.advanced.wordReplacements.fromLabel")}
              variant="compact"
              disabled={busy}
            />
            <span aria-hidden="true" className="text-sm text-text/60">
              →
            </span>
            <Input
              type="text"
              className="max-w-40"
              value={to}
              onChange={(e) => setTo(e.target.value)}
              onKeyDown={handleKeyDown}
              placeholder={t(
                "settings.advanced.wordReplacements.toPlaceholder",
              )}
              aria-label={t("settings.advanced.wordReplacements.toLabel")}
              variant="compact"
              disabled={busy}
            />
            <Button
              onClick={handleAdd}
              disabled={!canAdd}
              variant="primary"
              size="md"
            >
              {t("settings.advanced.wordReplacements.add")}
            </Button>
          </div>
        </SettingContainer>
        {rules.length > 0 && (
          <ul
            className={`px-4 py-2 ${grouped ? "" : "rounded-lg border border-line"} space-y-1`}
          >
            {rules.map((rule, index) => (
              <li
                key={`${rule.from}-${index}`}
                className="flex items-center justify-between gap-2 text-sm"
              >
                <span className="min-w-0 break-words">
                  {rule.from} →{" "}
                  {rule.to || (
                    <em className="text-text/60">
                      {t("settings.advanced.wordReplacements.removed")}
                    </em>
                  )}
                </span>
                <Button
                  onClick={() => handleRemove(index)}
                  disabled={busy}
                  variant="secondary"
                  size="sm"
                  aria-label={t("settings.advanced.wordReplacements.remove", {
                    phrase: rule.from,
                  })}
                >
                  {t("settings.advanced.wordReplacements.removeShort")}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </>
    );
  },
);
