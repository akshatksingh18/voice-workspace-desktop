import React from "react";
import { useTranslation } from "react-i18next";
import { Settings2 } from "lucide-react";
import AppWordmark from "./icons/AppWordmark";
import { useSettings } from "../hooks/useSettings";
import { waitingWords } from "./settings/dictionary/customWords";
import {
  GeneralSettings,
  AdvancedSettings,
  AboutSettings,
  PostProcessingSettings,
  ModelsSettings,
  DictionarySettings,
  SnippetsSettings,
  StyleSettings,
} from "./settings";
import { DictationPage } from "./dictation/DictationPage";
import { InsightsPage } from "./insights/InsightsPage";
import { NotesPage } from "./notes/NotesPage";
import { MeetingsPage } from "./meetings/MeetingsPage";

interface SectionConfig {
  labelKey: string;
  /** A tab across the top, or an entry in the Settings page's list. */
  place: "tab" | "settings";
  /** `null` when App renders the section itself (it hands it something). */
  component: React.ComponentType | null;
  enabled?: (settings: any) => boolean;
}

export const SECTIONS_CONFIG = {
  dictation: {
    labelKey: "sections.dictation",
    place: "tab",
    component: DictationPage,
  },
  meetings: {
    labelKey: "sections.meetings",
    place: "tab",
    component: MeetingsPage,
  },
  notes: {
    labelKey: "sections.notes",
    place: "tab",
    component: NotesPage,
  },
  dictionary: {
    labelKey: "sections.dictionary",
    place: "tab",
    component: DictionarySettings,
  },
  snippets: {
    labelKey: "sections.snippets",
    place: "tab",
    component: SnippetsSettings,
  },
  style: {
    labelKey: "sections.style",
    place: "tab",
    component: StyleSettings,
  },
  insights: {
    labelKey: "sections.insights",
    place: "tab",
    component: InsightsPage,
  },
  general: {
    labelKey: "sections.general",
    place: "settings",
    component: GeneralSettings,
  },
  models: {
    labelKey: "sections.models",
    place: "settings",
    component: ModelsSettings,
  },
  advanced: {
    labelKey: "sections.advanced",
    place: "settings",
    component: AdvancedSettings,
  },
  postprocessing: {
    labelKey: "sections.postProcessing",
    place: "settings",
    component: PostProcessingSettings,
    enabled: (settings) => settings?.post_process_enabled ?? false,
  },
  debug: {
    labelKey: "sections.debug",
    place: "settings",
    component: null,
    enabled: (settings) => settings?.debug_mode ?? false,
  },
  about: {
    labelKey: "sections.about",
    place: "settings",
    component: AboutSettings,
  },
} as const satisfies Record<string, SectionConfig>;

export type Section = keyof typeof SECTIONS_CONFIG;

const sectionsIn = (place: SectionConfig["place"], settings: unknown) =>
  (Object.entries(SECTIONS_CONFIG) as [Section, SectionConfig][]).filter(
    ([, config]) =>
      config.place === place && (config.enabled?.(settings) ?? true),
  );

export const isSettingsSection = (section: Section) =>
  SECTIONS_CONFIG[section].place === "settings";

interface NavigationProps {
  activeSection: Section;
  onSectionChange: (section: Section) => void;
}

const TAB =
  "relative flex shrink-0 cursor-pointer items-center gap-1.5 rounded-t-lg px-3 font-display text-[14px] leading-none transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-band-signal";
const TAB_ON =
  "h-9 bg-desk font-semibold text-text before:absolute before:inset-x-0 before:top-0 before:h-[3px] before:rounded-t-lg before:bg-signal";
const TAB_OFF = "h-8 text-band-dim hover:bg-band-line hover:text-band-ink";

/** The bar across the top: the app's name, a tab for each page, Settings. */
export const TopBar: React.FC<NavigationProps> = ({
  activeSection,
  onSectionChange,
}) => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const inSettings = isSettingsSection(activeSection);
  const waiting = waitingWords(
    settings?.suggested_words,
    settings?.custom_words,
  ).length;

  return (
    <nav
      aria-label={t("sections.label")}
      className="flex h-[52px] shrink-0 items-end gap-0.5 bg-band px-4"
    >
      <AppWordmark
        className="me-3 shrink-0 self-center text-band-ink"
        nameClassName="max-[960px]:sr-only"
      />
      {sectionsIn("tab", settings).map(([id, config]) => {
        const active = activeSection === id;
        return (
          <button
            key={id}
            type="button"
            aria-current={active ? "page" : undefined}
            onClick={() => onSectionChange(id)}
            className={`${TAB} ${active ? TAB_ON : TAB_OFF}`}
          >
            <span>{t(config.labelKey)}</span>
            {id === "dictionary" && waiting > 0 && (
              <span
                className="min-w-4 rounded-md bg-band-signal px-1 text-center text-[11px] font-semibold leading-4 text-[#10201f]"
                title={t("dictionary.learn.count", { count: waiting })}
                aria-label={t("dictionary.learn.count", { count: waiting })}
              >
                {waiting}
              </span>
            )}
          </button>
        );
      })}
      <button
        type="button"
        aria-current={inSettings ? "page" : undefined}
        onClick={() => {
          if (!inSettings) onSectionChange("general");
        }}
        className={`ms-auto ${TAB} ${inSettings ? TAB_ON : TAB_OFF}`}
      >
        <Settings2 width={15} height={15} aria-hidden="true" />
        <span>{t("sections.settings")}</span>
      </button>
    </nav>
  );
};

/** The Settings page's own list of sections. */
export const SettingsList: React.FC<NavigationProps> = ({
  activeSection,
  onSectionChange,
}) => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  return (
    <nav
      aria-label={t("sections.settingsList")}
      className="w-40 shrink-0 overflow-y-auto py-6 ps-4"
    >
      <ul className="border-s border-line">
        {sectionsIn("settings", settings).map(([id, config]) => {
          const active = activeSection === id;
          return (
            <li key={id}>
              <button
                type="button"
                aria-current={active ? "page" : undefined}
                onClick={() => onSectionChange(id)}
                className={`-ms-px block w-full cursor-pointer border-s-[3px] py-1.5 ps-3 text-start font-display text-[14px] transition-colors focus:outline-none focus-visible:bg-wash ${
                  active
                    ? "border-logo-primary font-semibold text-text"
                    : "border-transparent text-ink-2 hover:border-line-strong hover:text-text"
                }`}
              >
                {t(config.labelKey)}
              </button>
            </li>
          );
        })}
      </ul>
    </nav>
  );
};
