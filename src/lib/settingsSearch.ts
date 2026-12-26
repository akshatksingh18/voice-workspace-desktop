import type { AppSettings } from "@/bindings";
import type { Section } from "@/components/Navigation";

/** What decides whether a setting is on its page at all. */
interface Shown {
  settings: Partial<AppSettings>;
  os: string;
}

interface SettingRow {
  section: Section;
  /** Translation key of the row's title, which is also how the row is found
   * on its page (`data-setting`). */
  title: string;
  description?: string;
  /** Key under `settingsSearch.words`: other words people look for. */
  words?: string;
  when?: (shown: Shown) => boolean;
}

const experimental = ({ settings }: Shown) =>
  settings.experimental_enabled ?? false;
const debug = ({ settings }: Shown) => settings.debug_mode ?? false;
const notLinux = ({ os }: Shown) => os !== "linux";

const row = (
  section: Section,
  title: string,
  more: Partial<SettingRow> = {},
): SettingRow => ({
  section,
  title,
  description: title.replace(/\.(title|label|name|toggle)$/, ".description"),
  ...more,
});

const shortcut = (id: string, more: Partial<SettingRow> = {}) =>
  row(
    more.section ?? "general",
    `settings.general.shortcut.bindings.${id}.name`,
    {
      words: "shortcut",
      ...more,
    },
  );
const advanced = (name: string, more: Partial<SettingRow> = {}) =>
  row("advanced", `settings.advanced.${name}`, more);

/** Every setting the search finds, in the order of its page. */
export const SETTING_ROWS: SettingRow[] = [
  shortcut("transcribe"),
  shortcut("transcribe_2"),
  row("general", "settings.general.shortcutActivation.title", {
    words: "shortcut",
  }),
  row("general", "settings.general.silenceStop.title"),
  shortcut("cancel", { when: notLinux }),
  shortcut("paste_last"),
  shortcut("word_for_word"),
  shortcut("quick_note"),
  shortcut("mark_moment"),
  shortcut("voice_command", {
    section: "commands",
    when: ({ settings }) => !!settings.bindings?.voice_command,
  }),
  row("commands", "commandsPage.wake.label", {
    description: "commandsPage.wake.about",
    when: ({ os }) => os === "windows",
  }),
  row("commands", "commandsPage.notch.label", {
    description: "commandsPage.notch.about",
    when: ({ os }) => os === "windows",
  }),
  shortcut("ask_screen", {
    section: "commands",
    when: ({ settings }) => !!settings.bindings?.ask_screen,
  }),
  shortcut("step_helper", {
    section: "commands",
    when: ({ settings }) => !!settings.bindings?.step_helper,
  }),
  row("general", "settings.general.shortcutExcluded.label", {
    description: "settings.general.shortcutExcluded.hint",
    words: "shortcut",
    when: notLinux,
  }),
  row("general", "settings.general.preferredLanguages.title"),
  row("general", "settings.voiceWorkspace.preferBatch.label"),
  row("general", "settings.voiceWorkspace.preloadModel.label"),
  row("general", "settings.sound.microphone.title", { words: "microphone" }),
  row("general", "settings.sound.backupMicrophones.title", {
    words: "microphone",
    when: ({ settings }) =>
      !["", "default"].includes(
        (settings.selected_microphone ?? "").toLowerCase(),
      ),
  }),
  row("general", "settings.debug.muteWhileRecording.label"),
  row("general", "settings.sound.audioFeedback.label"),
  row("general", "settings.sound.outputDevice.title"),
  row("general", "settings.sound.volume.title"),
  advanced("startHidden.label", { words: "startup" }),
  advanced("autostart.label", { words: "startup" }),
  advanced("showTrayIcon.label"),
  advanced("overlay.style.title", { words: "bar" }),
  advanced("overlay.position.title", {
    words: "bar",
    when: ({ settings }) => settings.overlay_style !== "none",
  }),
  advanced("overlay.place.title", {
    words: "bar move left right middle",
    when: ({ settings, os }) =>
      os === "windows" && settings.overlay_style !== "none",
  }),
  advanced("overlay.resting.label", {
    words: "bar",
    when: ({ settings, os }) =>
      os === "windows" && settings.overlay_style !== "none",
  }),
  advanced("modelUnload.title"),
  advanced("experimentalToggle.label"),
  advanced("settingsFile.title", { words: "file" }),
  advanced("pasteMethod.title"),
  advanced("clipboardHandling.title"),
  advanced("autoSubmit.title"),
  advanced("spokenSend.label"),
  advanced("pasteToStart.label", { when: ({ os }) => os === "windows" }),
  advanced("reviewBeforePaste.label", {
    words: "edit review preview",
    when: ({ settings, os }) =>
      os === "windows" && settings.overlay_style !== "none",
  }),
  advanced("voiceActivityDetection.title"),
  advanced("longFormChunking.title"),
  advanced("cleanupPreset.title"),
  advanced("fillerWordRemoval.title"),
  advanced("technicalFormatting.title"),
  advanced("spokenCorrections.title"),
  advanced("correctLast.label", { when: ({ os }) => os === "windows" }),
  advanced("structuredParagraphs.title"),
  row("advanced", "settings.debug.appendTrailingSpace.label"),
  row("advanced", "settings.debug.historyLimit.title"),
  row("advanced", "settings.debug.recordingRetention.title", {
    words: "delete",
  }),
  row("advanced", "settings.retention.meetings.title", { words: "delete" }),
  row("advanced", "settings.retention.notes.title", { words: "delete" }),
  row("advanced", "settings.retention.trash.title", { words: "delete" }),
  row("advanced", "settings.debug.postProcessingToggle.label", {
    when: experimental,
  }),
  advanced("localCleanup.title", { when: experimental }),
  advanced("voiceEdit.title", { when: experimental }),
  shortcut("voice_edit", { section: "advanced", when: experimental }),
  shortcut("fix_text", { section: "advanced", when: experimental }),
  advanced("savedEdits.title", { when: experimental }),
  row("advanced", "settings.debug.keyboardImplementation.title", {
    when: experimental,
  }),
  advanced("lazyStreamClose.label", {
    words: "microphone",
    when: experimental,
  }),
  advanced("vadBackend.title", { when: experimental }),
  row("style", "style.toggle", { description: "style.toggleDescription" }),
  row("style", "style.cursor.toggle", {
    description: "style.cursor.description",
  }),
  row("insights", "insights.goal.title"),
  row("dictionary", "dictionary.boxNames.toggle"),
  row("dictionary", "dictionary.learn.toggle"),
  row("debug", "settings.debug.logLevel.title", { when: debug }),
  row("debug", "settings.debug.pasteDelay.title", { when: debug }),
  row("debug", "settings.debug.holdThreshold.title", { when: debug }),
  row("debug", "settings.debug.recordingBuffer.title", { when: debug }),
  row("debug", "settings.debug.alwaysOnMicrophone.label", {
    words: "microphone",
    when: debug,
  }),
  row("about", "theme.title", { words: "theme" }),
  row("about", "textSize.title", { words: "textSize" }),
  row("about", "settings.about.version.title"),
  row("about", "settings.about.updates.title"),
  row("about", "settings.about.appDataDirectory.title"),
  row("about", "settings.debug.logDirectory.title"),
];

export interface FoundSetting {
  section: Section;
  title: string;
}

/** The settings that hold every word of `query`, best first: words in the
 * title, then words only in the explanation. */
export const findSettings = (
  query: string,
  shown: Shown,
  t: (key: string) => string,
): FoundSetting[] => {
  const wanted = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (wanted.length === 0) return [];
  const all = (text: string) => wanted.every((word) => text.includes(word));
  const found: { rank: number; setting: FoundSetting }[] = [];
  for (const { section, title, description, words, when } of SETTING_ROWS) {
    if (when && !when(shown)) continue;
    const name = t(title);
    const lower = name.toLowerCase();
    const rest = [
      lower,
      description ? t(description).toLowerCase() : "",
      words ? t(`settingsSearch.words.${words}`) : "",
    ].join(" ");
    if (!all(rest)) continue;
    const rank = lower.startsWith(wanted[0]) ? 0 : all(lower) ? 1 : 2;
    found.push({ rank, setting: { section, title: name } });
  }
  return found.sort((a, b) => a.rank - b.rank).map(({ setting }) => setting);
};
