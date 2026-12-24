import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useSettings } from "../../hooks/useSettings";
import { Input } from "../ui/Input";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import type { SavedEdit } from "@/bindings";
import { removeFromList } from "@/stores/removeFromList";
import { cueKey } from "./Snippets";

const MAX_NAME = 40;
const MAX_INSTRUCTION = 400;

/** Voice Edit instructions kept under a name, used by saying the name. */
export const SavedEdits: React.FC<{ grouped?: boolean }> = ({
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const [name, setName] = useState("");
  const [instruction, setInstruction] = useState("");
  const [editing, setEditing] = useState<number | null>(null);
  const saved: SavedEdit[] = getSetting("saved_edits") || [];
  const busy = isUpdating("saved_edits");
  const key = cueKey(name);
  const canSave = !busy && key.length > 0 && instruction.trim().length > 0;

  const reset = () => {
    setName("");
    setInstruction("");
    setEditing(null);
  };

  const save = () => {
    if (!canSave) return;
    if (saved.some((e, i) => i !== editing && cueKey(e.name) === key)) {
      toast.error(t("settings.advanced.savedEdits.duplicate"));
      return;
    }
    const edit = { name: name.trim(), instruction: instruction.trim() };
    updateSetting(
      "saved_edits",
      editing === null
        ? [...saved, edit]
        : saved.map((old, i) => (i === editing ? edit : old)),
    );
    reset();
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Enter") {
      event.preventDefault();
      save();
    } else if (event.key === "Escape" && editing !== null) {
      reset();
    }
  };

  return (
    <>
      <SettingContainer
        title={t("settings.advanced.savedEdits.title")}
        description={t("settings.advanced.savedEdits.description")}
        descriptionMode="tooltip"
        grouped={grouped}
        layout="stacked"
      >
        <div className="flex flex-wrap items-center gap-2">
          <Input
            type="text"
            className="w-32"
            value={name}
            maxLength={MAX_NAME}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={onKeyDown}
            placeholder={t("settings.advanced.savedEdits.namePlaceholder")}
            aria-label={t("settings.advanced.savedEdits.nameLabel")}
            variant="compact"
            disabled={busy}
          />
          <Input
            type="text"
            className="min-w-48 flex-1"
            value={instruction}
            maxLength={MAX_INSTRUCTION}
            onChange={(e) => setInstruction(e.target.value)}
            onKeyDown={onKeyDown}
            placeholder={t(
              "settings.advanced.savedEdits.instructionPlaceholder",
            )}
            aria-label={t("settings.advanced.savedEdits.instructionLabel")}
            variant="compact"
            disabled={busy}
          />
          <Button
            onClick={save}
            disabled={!canSave}
            variant="primary"
            size="md"
          >
            {editing === null
              ? t("settings.advanced.savedEdits.add")
              : t("settings.advanced.savedEdits.save")}
          </Button>
          {editing !== null && (
            <Button onClick={reset} variant="secondary" size="md">
              {t("settings.advanced.savedEdits.cancel")}
            </Button>
          )}
        </div>
      </SettingContainer>
      {saved.length > 0 && (
        <ul className="space-y-2 px-4 py-2">
          {saved.map((edit, index) => (
            <li
              key={edit.name}
              className={`flex items-start justify-between gap-2 text-sm ${
                index === editing ? "text-logo-primary" : ""
              }`}
            >
              <span className="min-w-0">
                <span className="font-medium">“{edit.name}”</span>
                <span className="block break-words text-ink-3">
                  {edit.instruction}
                </span>
              </span>
              <span className="flex shrink-0 gap-1">
                <Button
                  onClick={() => {
                    setEditing(index);
                    setName(edit.name);
                    setInstruction(edit.instruction);
                  }}
                  disabled={busy}
                  variant="secondary"
                  size="sm"
                  aria-label={t("settings.advanced.savedEdits.edit", {
                    name: edit.name,
                  })}
                >
                  {t("settings.advanced.savedEdits.editShort")}
                </Button>
                <Button
                  onClick={() => {
                    if (editing !== null) reset();
                    void removeFromList(
                      "saved_edits",
                      index,
                      edit.name,
                      (other) => cueKey(other.name),
                    );
                  }}
                  disabled={busy}
                  variant="secondary"
                  size="sm"
                  aria-label={t("settings.advanced.savedEdits.remove", {
                    name: edit.name,
                  })}
                >
                  {t("settings.advanced.savedEdits.removeShort")}
                </Button>
              </span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
};
