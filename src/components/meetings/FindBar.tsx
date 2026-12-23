/** Looks for words in a finished meeting's transcript, one match at a time. */
import React, { useEffect, useMemo } from "react";
import { ChevronDown, ChevronUp } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { Block } from "@/bindings";
import { IconButton } from "../notes/IconButton";
import { hasMatch } from "./meetingTranscript";

export const FindBar: React.FC<{
  blocks: Block[];
  find: string;
  onFind: (find: string) => void;
  /** The block shown now. */
  match: number | null;
  onMatch: (id: number | null) => void;
}> = ({ blocks, find, onFind, match, onMatch }) => {
  const { t } = useTranslation();
  const wanted = find.trim();
  const matches = useMemo(
    () =>
      wanted
        ? blocks
            .filter((block) => hasMatch(block.text, wanted))
            .map((block) => block.id)
        : [],
    [blocks, wanted],
  );
  const at = match === null ? -1 : matches.indexOf(match);

  // Without a match, or once it is corrected away, show the first one.
  useEffect(() => {
    if (at < 0) onMatch(matches[0] ?? null);
  }, [at, matches, onMatch]);

  const step = (by: number) => {
    if (matches.length === 0) return;
    onMatch(matches[(at + by + matches.length) % matches.length]);
  };

  return (
    <div className="flex items-center gap-1.5">
      <input
        type="search"
        value={find}
        onChange={(event) => onFind(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            step(event.shiftKey ? -1 : 1);
          }
          if (event.key === "Escape") onFind("");
        }}
        placeholder={t("meetings.find")}
        aria-label={t("meetings.find")}
        className="min-w-0 flex-1 rounded-lg border border-line-strong bg-background px-3 py-1.5 text-sm focus:border-logo-primary focus:outline-none"
      />
      {wanted && (
        <>
          <span role="status" className="px-1 text-xs tabular-nums text-ink-3">
            {matches.length === 0
              ? t("meetings.findNone")
              : t("meetings.findCount", {
                  at: Math.max(at, 0) + 1,
                  total: matches.length,
                })}
          </span>
          <IconButton
            label={t("meetings.findPrevious")}
            disabled={matches.length < 2}
            onClick={() => step(-1)}
          >
            <ChevronUp className="h-4 w-4" aria-hidden="true" />
          </IconButton>
          <IconButton
            label={t("meetings.findNext")}
            disabled={matches.length < 2}
            onClick={() => step(1)}
          >
            <ChevronDown className="h-4 w-4" aria-hidden="true" />
          </IconButton>
        </>
      )}
    </div>
  );
};
