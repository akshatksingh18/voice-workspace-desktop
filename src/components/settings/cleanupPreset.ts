/**
 * Cleanup presets: one choice that sets the text-cleanup switches together.
 * Raw keeps the words as recognized (English punctuation fixes stay on);
 * Light removes fillers, applies spoken layout and formatting, acts on spoken
 * corrections, and uses Local Cleanup when its files are downloaded;
 * Structured is Light plus paragraphs in long dictation. Any other mix of the
 * switches shows as Custom.
 */
export type CleanupPreset = "raw" | "light" | "structured" | "custom";

export interface CleanupSwitches {
  filler_word_removal_enabled: boolean;
  technical_formatting_enabled: boolean;
  spoken_corrections_enabled: boolean;
  local_cleanup_enabled: boolean;
  structured_paragraphs_enabled: boolean;
}

export const presetSwitches = (
  preset: Exclude<CleanupPreset, "custom">,
  localCleanupInstalled: boolean,
): CleanupSwitches => {
  const on = preset !== "raw";
  return {
    filler_word_removal_enabled: on,
    technical_formatting_enabled: on,
    spoken_corrections_enabled: on,
    local_cleanup_enabled: on && localCleanupInstalled,
    structured_paragraphs_enabled: preset === "structured",
  };
};

const same = (a: CleanupSwitches, b: CleanupSwitches) =>
  (Object.keys(a) as (keyof CleanupSwitches)[]).every(
    (key) => a[key] === b[key],
  );

export const presetOf = (
  switches: CleanupSwitches,
  localCleanupInstalled: boolean,
): CleanupPreset => {
  const presets = ["raw", "light", "structured"] as const;
  return (
    presets.find((preset) =>
      same(switches, presetSwitches(preset, localCleanupInstalled)),
    ) ?? "custom"
  );
};
