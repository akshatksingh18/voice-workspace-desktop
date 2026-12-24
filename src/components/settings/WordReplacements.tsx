import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useSettings } from "../../hooks/useSettings";
import { Input } from "../ui/Input";
import { Textarea } from "../ui/Textarea";
import { parseBulkRules } from "./dictionary/bulkRules";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import { removeFromList } from "@/stores/removeFromList";
import type { WordReplacement } from "@/bindings";

interface WordReplacementsProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

const MAX_LENGTH = 80;
// Above this many rules a filter box appears.
const FILTER_FROM = 8;

const tidy = (text: string) => text.replace(/\s+/g, " ").trim();

export const WordReplacements: React.FC<WordReplacementsProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const [from, setFrom] = useState("");
    const [to, setTo] = useState("");
    // The rule being edited, by index; null while adding.
    const [editing, setEditing] = useState<number | null>(null);
    const [filter, setFilter] = useState("");
    // Pasted lines for adding several rules at once; null while closed.
    const [bulk, setBulk] = useState<string | null>(null);
    const rules: WordReplacement[] = getSetting("word_replacements") || [];
    const busy = isUpdating("word_replacements");
    const heard = tidy(from);
    const written = tidy(to);
    const canAdd =
      !busy &&
      heard.length > 0 &&
      heard.length <= MAX_LENGTH &&
      written.length <= MAX_LENGTH;

    const resetForm = () => {
      setFrom("");
      setTo("");
      setEditing(null);
    };

    const handleAdd = () => {
      if (!canAdd) return;
      const existing = rules.findIndex(
        (rule, index) =>
          index !== editing && rule.from.toLowerCase() === heard.toLowerCase(),
      );
      if (existing >= 0) {
        toast.error(
          t("settings.advanced.wordReplacements.duplicate", { phrase: heard }),
        );
        return;
      }
      const rule = { from: heard, to: written };
      updateSetting(
        "word_replacements",
        editing === null
          ? [...rules, rule]
          : rules.map((old, index) => (index === editing ? rule : old)),
      );
      resetForm();
    };

    const handleBulkAdd = () => {
      if (bulk === null) return;
      const { rules: added, skipped } = parseBulkRules(bulk, rules);
      if (added.length > 0) {
        updateSetting("word_replacements", [...rules, ...added]);
        setBulk(null);
      }
      toast(
        t("settings.advanced.wordReplacements.bulkResult", {
          count: added.length,
          skipped,
        }),
      );
    };

    const handleEdit = (index: number) => {
      setEditing(index);
      setFrom(rules[index].from);
      setTo(rules[index].to);
    };

    const handleRemove = (index: number) => {
      if (editing !== null) resetForm();
      void removeFromList(
        "word_replacements",
        index,
        rules[index].from,
        (rule) => rule.from.toLowerCase(),
      );
    };

    const handleKeyDown = (e: React.KeyboardEvent) => {
      if (e.key === "Enter") {
        e.preventDefault();
        handleAdd();
      } else if (e.key === "Escape" && editing !== null) {
        e.preventDefault();
        resetForm();
      }
    };

    const needle = filter.trim().toLowerCase();
    const shown = rules
      .map((rule, index) => ({ rule, index }))
      .filter(
        ({ rule }) =>
          !needle ||
          rule.from.toLowerCase().includes(needle) ||
          rule.to.toLowerCase().includes(needle),
      );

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
              {editing === null
                ? t("settings.advanced.wordReplacements.add")
                : t("settings.advanced.wordReplacements.save")}
            </Button>
            {editing !== null && (
              <Button onClick={resetForm} variant="secondary" size="md">
                {t("settings.advanced.wordReplacements.cancel")}
              </Button>
            )}
            {bulk === null && editing === null && (
              <Button
                onClick={() => setBulk("")}
                disabled={busy}
                variant="secondary"
                size="md"
              >
                {t("settings.advanced.wordReplacements.bulkOpen")}
              </Button>
            )}
          </div>
          {bulk !== null && (
            <div className="mt-2 flex flex-col gap-2">
              <Textarea
                value={bulk}
                onChange={(e) => setBulk(e.target.value)}
                placeholder={
                  "cuba ernets -> Kubernetes\npost gress -> PostgreSQL"
                }
                aria-label={t("settings.advanced.wordReplacements.bulkLabel")}
                variant="compact"
                className="w-full font-normal"
                autoFocus
              />
              <p className="text-xs text-ink-3">
                {t("settings.advanced.wordReplacements.bulkHint")}
              </p>
              <div className="flex items-center gap-2">
                <Button
                  onClick={handleBulkAdd}
                  disabled={busy || !bulk.trim()}
                  variant="primary"
                  size="sm"
                >
                  {t("settings.advanced.wordReplacements.bulkAdd")}
                </Button>
                <Button
                  onClick={() => setBulk(null)}
                  variant="secondary"
                  size="sm"
                >
                  {t("settings.advanced.wordReplacements.cancel")}
                </Button>
              </div>
            </div>
          )}
        </SettingContainer>
        {rules.length > 0 && (
          <div
            className={`px-4 py-2 ${grouped ? "" : "rounded-lg border border-line"} space-y-2`}
          >
            {rules.length > FILTER_FROM && (
              <Input
                type="search"
                className="max-w-60"
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder={t("settings.advanced.wordReplacements.filter")}
                aria-label={t("settings.advanced.wordReplacements.filter")}
                variant="compact"
              />
            )}
            <ul className="space-y-1">
              {shown.map(({ rule, index }) => (
                <li
                  key={`${rule.from}-${index}`}
                  className={`flex items-center justify-between gap-2 text-sm ${
                    index === editing ? "text-logo-primary" : ""
                  }`}
                >
                  <span className="min-w-0 break-words">
                    {rule.from} →{" "}
                    {rule.to || (
                      <em className="text-text/60">
                        {t("settings.advanced.wordReplacements.removed")}
                      </em>
                    )}
                  </span>
                  <span className="flex shrink-0 gap-1">
                    <Button
                      onClick={() => handleEdit(index)}
                      disabled={busy}
                      variant="secondary"
                      size="sm"
                      aria-label={t("settings.advanced.wordReplacements.edit", {
                        phrase: rule.from,
                      })}
                    >
                      {t("settings.advanced.wordReplacements.editShort")}
                    </Button>
                    <Button
                      onClick={() => handleRemove(index)}
                      disabled={busy}
                      variant="secondary"
                      size="sm"
                      aria-label={t(
                        "settings.advanced.wordReplacements.remove",
                        { phrase: rule.from },
                      )}
                    >
                      {t("settings.advanced.wordReplacements.removeShort")}
                    </Button>
                  </span>
                </li>
              ))}
              {shown.length === 0 && (
                <li className="text-sm text-ink-3">
                  {t("settings.advanced.wordReplacements.noMatch")}
                </li>
              )}
            </ul>
          </div>
        )}
      </>
    );
  },
);
