/** Tags on a note or a meeting: the editor, and the chips a list filters by. */
import React, { useState } from "react";
import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { addTag } from "./noteDraft";

export const TagField: React.FC<{
  tags: string[];
  onChange: (tags: string[]) => void;
}> = ({ tags, onChange }) => {
  const { t } = useTranslation();
  const [text, setText] = useState("");

  const add = () => {
    const next = addTag(tags, text);
    if (next !== tags) onChange(next);
    setText("");
  };

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {tags.map((tag) => (
        <span
          key={tag}
          className="flex items-center gap-1 rounded-md border border-line-strong px-2 text-xs text-ink-2"
        >
          {tag}
          <button
            type="button"
            aria-label={t("notes.removeTag", { tag })}
            onClick={() => onChange(tags.filter((other) => other !== tag))}
            className="cursor-pointer text-ink-3 hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <X className="h-3 w-3" aria-hidden="true" />
          </button>
        </span>
      ))}
      <input
        value={text}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.nativeEvent.isComposing) add();
        }}
        onBlur={add}
        placeholder={t("notes.tagPlaceholder")}
        aria-label={t("notes.addTag")}
        className="w-20 rounded-md border border-transparent bg-transparent px-2 text-xs placeholder:text-ink-3 hover:border-line-strong focus:border-logo-primary focus:outline-none"
      />
    </div>
  );
};

export const Chip: React.FC<{
  on: boolean;
  onClick: () => void;
  children: React.ReactNode;
}> = ({ on, onClick, children }) => (
  <button
    type="button"
    aria-pressed={on}
    onClick={onClick}
    className={`cursor-pointer rounded-md border px-2 py-0.5 text-xs transition-colors focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
      on
        ? "border-background-ui bg-background-ui text-background"
        : "border-line-strong text-ink-2 hover:bg-wash"
    }`}
  >
    {children}
  </button>
);
