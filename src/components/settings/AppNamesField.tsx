import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { useSettings } from "../../hooks/useSettings";
import { Input } from "../ui/Input";

const MAX_APP_NAME = 60;

/** An app or site name as it is matched: no folder, no `.exe`, lowercase. */
export const normalizeAppName = (name: string) => {
  const base = name.trim().split(/[\\/]/).pop() ?? "";
  const lower = base.split(/\s+/).filter(Boolean).join(" ").toLowerCase();
  return (lower.endsWith(".exe") ? lower.slice(0, -4) : lower)
    .trimEnd()
    .slice(0, MAX_APP_NAME);
};

interface AppNamesFieldProps {
  setting: "cursor_text_excluded_apps" | "shortcut_excluded_apps";
  label: string;
  hint?: string;
}

/** A list of programs, typed with commas between them. */
export const AppNamesField: React.FC<AppNamesFieldProps> = ({
  setting,
  label,
  hint,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const saved = (getSetting(setting) ?? []).join(", ");
  const [draft, setDraft] = useState<string | null>(null);

  const save = () => {
    if (draft === null) return;
    const names = draft.split(",").map(normalizeAppName).filter(Boolean);
    setDraft(null);
    if (names.join(", ") !== saved) {
      updateSetting(setting, [...new Set(names)]);
    }
  };

  return (
    <div data-setting={label} className="px-4 py-3 text-sm">
      <label className="flex flex-wrap items-center gap-2">
        <span>{label}</span>
        <Input
          type="text"
          className="min-w-56 flex-1"
          value={draft ?? saved}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={save}
          onKeyDown={(e) => {
            if (e.key === "Enter") save();
          }}
          placeholder={t("style.cursor.excludedPlaceholder")}
          variant="compact"
          maxLength={2000}
        />
      </label>
      {hint && <p className="mt-1 text-xs text-ink-3">{hint}</p>}
    </div>
  );
};
