import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { Textarea } from "../../ui/Textarea";
import { useSettings } from "../../../hooks/useSettings";

/** Shows what the text rules make of a typed sentence; nothing is saved. */
export const TryRules: React.FC = () => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const [text, setText] = useState("");
  const [result, setResult] = useState<string | null>(null);

  // Again after a pause in typing, and when a rule on this page changes.
  useEffect(() => {
    if (!text.trim()) {
      setResult(null);
      return;
    }
    let current = true;
    const timer = setTimeout(async () => {
      try {
        const answer = await commands.tryTextRules(text);
        if (current) setResult(answer.status === "ok" ? answer.data : null);
      } catch (error) {
        console.error("Failed to try the text rules:", error);
        if (current) setResult(null);
      }
    }, 250);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [text, settings]);

  return (
    <SettingsGroup
      title={t("dictionary.try.title")}
      description={t("dictionary.try.description")}
    >
      <div className="space-y-3 px-4 py-4">
        <Textarea
          variant="compact"
          className="block w-full font-normal"
          aria-label={t("dictionary.try.label")}
          placeholder={t("dictionary.try.placeholder")}
          maxLength={2000}
          spellCheck={false}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
        <div aria-live="polite">
          {result !== null && (
            <>
              <p className="text-[13px] text-ink-2">
                {t(
                  result === text.trim()
                    ? "dictionary.try.same"
                    : "dictionary.try.pasted",
                )}
              </p>
              {result !== text.trim() && (
                <p
                  data-testid="rules-result"
                  className="mt-1 whitespace-pre-wrap break-words text-sm"
                >
                  {result || t("dictionary.try.nothing")}
                </p>
              )}
            </>
          )}
        </div>
      </div>
    </SettingsGroup>
  );
};
