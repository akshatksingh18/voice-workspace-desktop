import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { toast } from "sonner";
import { useSettings } from "../../hooks/useSettings";
import { Input } from "../ui/Input";
import { Textarea } from "../ui/Textarea";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import { commands, type Snippet } from "@/bindings";
import { removeFromList } from "@/stores/removeFromList";

interface SnippetsProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

const MAX_CUE = 60;
const MAX_TEXT = 4000;

// Hesitations a cue may carry; the backend's `cue_key` leaves the same out.
const CUE_HESITATIONS = new Set([
  "um",
  "uh",
  "uhm",
  "umm",
  "er",
  "erm",
  "ah",
  "hmm",
  "mm",
]);

/** A cue as the backend compares it: lowercase words, hesitations left out. */
export const cueKey = (cue: string) =>
  cue
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter((word) => word && !CUE_HESITATIONS.has(word))
    .join(" ");

export const Snippets: React.FC<SnippetsProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const [cue, setCue] = useState("");
    const [text, setText] = useState("");
    const [inline, setInline] = useState(false);
    const [editing, setEditing] = useState<number | null>(null);
    const snippets: Snippet[] = getSetting("snippets") || [];
    const busy = isUpdating("snippets");
    const key = cueKey(cue);
    // Only a cue of two or more words may expand inside a sentence.
    const canInline = key.split(" ").length >= 2;
    const canSave =
      !busy &&
      key.length > 0 &&
      cue.trim().length <= MAX_CUE &&
      text.trim().length > 0 &&
      text.length <= MAX_TEXT;

    const reset = () => {
      setCue("");
      setText("");
      setInline(false);
      setEditing(null);
    };

    // Text highlighted in another app (App.tsx opens this page for it).
    const cueField = useRef<HTMLInputElement>(null);
    useEffect(() => {
      const openDraft = async () => {
        const draft = await commands.takeSnippetDraft();
        if (!draft) return;
        reset();
        setText(draft);
        cueField.current?.scrollIntoView({ block: "center" });
        cueField.current?.focus();
      };
      openDraft();
      const unlisten = listen("snippet-draft", openDraft);
      return () => {
        unlisten.then((fn) => fn());
      };
    }, []);

    const handleSave = () => {
      if (!canSave) return;
      const clash = snippets.findIndex(
        (snippet, index) => index !== editing && cueKey(snippet.cue) === key,
      );
      if (clash >= 0) {
        // Name the snippet already saved, as the list shows it.
        toast.error(
          t("dictionary.snippets.duplicate", { cue: snippets[clash].cue }),
        );
        return;
      }
      const snippet = {
        cue: cue.trim(),
        text: text.trimEnd(),
        inline: inline && canInline,
      };
      updateSetting(
        "snippets",
        editing === null
          ? [...snippets, snippet]
          : snippets.map((old, index) => (index === editing ? snippet : old)),
      );
      reset();
    };

    const handleEdit = (index: number) => {
      setEditing(index);
      setCue(snippets[index].cue);
      setText(snippets[index].text);
      setInline(snippets[index].inline ?? false);
    };

    const handleRemove = (index: number) => {
      if (editing !== null) reset();
      void removeFromList("snippets", index, snippets[index].cue, (snippet) =>
        cueKey(snippet.cue),
      );
    };

    return (
      <>
        <SettingContainer
          title={t("dictionary.snippets.title")}
          description={t("dictionary.snippets.description")}
          descriptionMode={descriptionMode}
          grouped={grouped}
          layout="stacked"
        >
          <div className="flex flex-col gap-2">
            <Input
              ref={cueField}
              type="text"
              className="max-w-60"
              value={cue}
              onChange={(e) => setCue(e.target.value)}
              placeholder={t("dictionary.snippets.cuePlaceholder")}
              aria-label={t("dictionary.snippets.cueLabel")}
              variant="compact"
              disabled={busy}
            />
            <Textarea
              value={text}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                  e.preventDefault();
                  handleSave();
                } else if (e.key === "Escape" && editing !== null) {
                  reset();
                }
              }}
              placeholder={t("dictionary.snippets.textPlaceholder")}
              aria-label={t("dictionary.snippets.textLabel")}
              variant="compact"
              className="w-full font-normal"
              disabled={busy}
            />
            <p className="text-xs text-ink-3">
              {t("dictionary.snippets.fieldsHint")}
            </p>
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={inline && canInline}
                disabled={busy || !canInline}
                onChange={(e) => setInline(e.target.checked)}
                className="accent-logo-primary"
              />
              <span className={canInline ? "" : "text-ink-3"}>
                {t("dictionary.snippets.inline")}
              </span>
            </label>
            <div className="flex items-center gap-2">
              <Button
                onClick={handleSave}
                disabled={!canSave}
                variant="primary"
                size="md"
              >
                {editing === null
                  ? t("dictionary.snippets.add")
                  : t("dictionary.snippets.save")}
              </Button>
              {editing !== null && (
                <Button onClick={reset} variant="secondary" size="md">
                  {t("dictionary.snippets.cancel")}
                </Button>
              )}
            </div>
          </div>
        </SettingContainer>
        {snippets.length > 0 && (
          <ul
            className={`px-4 py-2 ${grouped ? "" : "rounded-lg border border-line"} space-y-2`}
          >
            {snippets.map((snippet, index) => (
              <li
                key={`${snippet.cue}-${index}`}
                className={`flex items-start justify-between gap-2 text-sm ${
                  index === editing ? "text-logo-primary" : ""
                }`}
              >
                <span className="min-w-0">
                  <span className="font-medium">“{snippet.cue}”</span>
                  {snippet.inline && (
                    <span className="ms-2 text-xs text-ink-3">
                      {t("dictionary.snippets.inlineTag")}
                    </span>
                  )}
                  <span className="block text-ink-3 whitespace-pre-wrap break-words line-clamp-3">
                    {snippet.text}
                  </span>
                </span>
                <span className="flex shrink-0 gap-1">
                  <Button
                    onClick={() => handleEdit(index)}
                    disabled={busy}
                    variant="secondary"
                    size="sm"
                    aria-label={t("dictionary.snippets.edit", {
                      cue: snippet.cue,
                    })}
                  >
                    {t("dictionary.snippets.editShort")}
                  </Button>
                  <Button
                    onClick={() => handleRemove(index)}
                    disabled={busy}
                    variant="secondary"
                    size="sm"
                    aria-label={t("dictionary.snippets.remove", {
                      cue: snippet.cue,
                    })}
                  >
                    {t("dictionary.snippets.removeShort")}
                  </Button>
                </span>
              </li>
            ))}
          </ul>
        )}
      </>
    );
  },
);
