import React, { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  BookOpen,
  ChartNoAxesColumn,
  Mic,
  NotebookPen,
  Scissors,
  Search,
  Settings2,
  Type,
  Users,
  Zap,
  type LucideIcon,
} from "lucide-react";
import AppWordmark from "./icons/AppWordmark";
import { useOsType } from "../hooks/useOsType";
import { useSettings } from "../hooks/useSettings";
import { findSettings, type FoundSetting } from "../lib/settingsSearch";
import { Input } from "./ui/Input";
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
import { CommandsPage } from "./commands/CommandsPage";
import { DictationPage } from "./dictation/DictationPage";
import { InsightsPage } from "./insights/InsightsPage";
import { NotesPage } from "./notes/NotesPage";
import { MeetingsPage } from "./meetings/MeetingsPage";

interface SectionConfig {
  labelKey: string;
  /** A page in the sidebar, or an entry in the Settings page's list. */
  place: "tab" | "settings";
  icon?: LucideIcon;
  /** `null` when App renders the section itself (it hands it something). */
  component: React.ComponentType | null;
  enabled?: (settings: any) => boolean;
}

export const SECTIONS_CONFIG = {
  dictation: {
    labelKey: "sections.dictation",
    place: "tab",
    icon: Mic,
    component: DictationPage,
  },
  commands: {
    labelKey: "sections.commands",
    place: "tab",
    icon: Zap,
    component: CommandsPage,
    // Only where the app has the shortcut: Windows.
    enabled: (settings) => !!settings?.bindings?.voice_command,
  },
  meetings: {
    labelKey: "sections.meetings",
    place: "tab",
    icon: Users,
    component: MeetingsPage,
  },
  notes: {
    labelKey: "sections.notes",
    place: "tab",
    icon: NotebookPen,
    component: NotesPage,
  },
  dictionary: {
    labelKey: "sections.dictionary",
    place: "tab",
    icon: BookOpen,
    component: DictionarySettings,
  },
  snippets: {
    labelKey: "sections.snippets",
    place: "tab",
    icon: Scissors,
    component: SnippetsSettings,
  },
  style: {
    labelKey: "sections.style",
    place: "tab",
    icon: Type,
    component: StyleSettings,
  },
  insights: {
    labelKey: "sections.insights",
    place: "tab",
    icon: ChartNoAxesColumn,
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

/** The tabs in order: Ctrl+1 opens the first. */
export const tabs = (settings: unknown) =>
  sectionsIn("tab", settings).map(([id]) => id);

export const isSettingsSection = (section: Section) =>
  SECTIONS_CONFIG[section].place === "settings";

interface NavigationProps {
  activeSection: Section;
  onSectionChange: (section: Section) => void;
}

const ITEM =
  "relative flex w-full shrink-0 cursor-pointer items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-start text-sm transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-logo-primary max-[759px]:justify-center";
const ITEM_ON = "bg-text/[0.08] font-medium text-text";
const ITEM_OFF = "text-ink-2 hover:bg-wash hover:text-text";
// A narrow window keeps the icons; the names are still read out.
const NAME = "max-[759px]:sr-only";

/** The app's name, its pages, and Settings with what App puts under it. */
export const Sidebar: React.FC<
  NavigationProps & { onSearch: () => void; children?: React.ReactNode }
> = ({ activeSection, onSectionChange, onSearch, children }) => {
  const { t } = useTranslation();
  const mac = useOsType() === "macos";
  const { settings } = useSettings();
  const inSettings = isSettingsSection(activeSection);
  const waiting = waitingWords(
    settings?.suggested_words,
    settings?.custom_words,
  ).length;

  return (
    <div className="flex w-52 shrink-0 flex-col gap-3 pb-3 ps-3 pe-3 pt-4 max-[759px]:w-14 max-[759px]:px-1.5">
      <AppWordmark
        className="shrink-0 px-2 max-[759px]:justify-center max-[759px]:px-0"
        nameClassName="max-[759px]:sr-only"
      />
      <button
        type="button"
        title={t("search.title")}
        onClick={onSearch}
        className={`${ITEM} border border-line-strong ${ITEM_OFF}`}
      >
        <Search className="size-4 shrink-0" aria-hidden="true" />
        <span className={NAME}>{t("search.button")}</span>
        <kbd
          aria-hidden="true"
          className="ms-auto font-sans text-[12px] text-ink-3 max-[759px]:hidden"
        >
          {t(mac ? "search.keysMac" : "search.keys")}
        </kbd>
      </button>
      <nav
        aria-label={t("sections.label")}
        className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto pt-2 [scrollbar-width:none]"
      >
        {sectionsIn("tab", settings).map(([id, config]) => {
          const active = activeSection === id;
          const Icon = config.icon;
          return (
            <button
              key={id}
              type="button"
              title={t(config.labelKey)}
              aria-current={active ? "page" : undefined}
              onClick={() => onSectionChange(id)}
              className={`${ITEM} ${active ? ITEM_ON : ITEM_OFF}`}
            >
              {Icon && (
                <Icon className="size-[18px] shrink-0" aria-hidden="true" />
              )}
              <span className={NAME}>{t(config.labelKey)}</span>
              {id === "dictionary" && waiting > 0 && (
                <span
                  className="ms-auto min-w-5 rounded-full bg-logo-primary px-1.5 text-center text-[11px] font-semibold leading-[18px] text-background max-[759px]:absolute max-[759px]:end-0 max-[759px]:top-0"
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
          title={t("sections.settings")}
          aria-current={inSettings ? "page" : undefined}
          onClick={() => {
            if (!inSettings) onSectionChange("general");
          }}
          className={`mt-auto ${ITEM} ${inSettings ? ITEM_ON : ITEM_OFF}`}
        >
          <Settings2 className="size-[18px] shrink-0" aria-hidden="true" />
          <span className={NAME}>{t("sections.settings")}</span>
        </button>
      </nav>
      {children}
    </div>
  );
};

export const SETTINGS_SEARCH_ID = "settings-search";

/** The Settings page's own list of sections, with a search over all of them. */
export const SettingsList: React.FC<
  NavigationProps & { onFound: (setting: FoundSetting) => void }
> = ({ activeSection, onSectionChange, onFound }) => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const os = useOsType();
  const [query, setQuery] = useState("");
  const results = useRef<HTMLUListElement>(null);
  const found = findSettings(query, { settings: settings ?? {}, os }, t);

  return (
    <nav
      aria-label={t("sections.settingsList")}
      className="flex w-48 shrink-0 flex-col gap-4 overflow-y-auto border-e border-line px-3 py-5"
    >
      <Input
        id={SETTINGS_SEARCH_ID}
        type="search"
        variant="compact"
        className="w-full"
        aria-label={t("settingsSearch.label")}
        placeholder={t("settingsSearch.label")}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && found[0]) onFound(found[0]);
          if (event.key === "Escape") setQuery("");
          if (event.key === "ArrowDown") {
            event.preventDefault();
            results.current?.querySelector("button")?.focus();
          }
        }}
      />
      {query.trim() !== "" && (
        <>
          <p role="status" className="sr-only">
            {t("settingsSearch.count", { count: found.length })}
          </p>
          {found.length === 0 && (
            <p className="text-[13px] leading-snug text-ink-2">
              {t("settingsSearch.none")}
            </p>
          )}
          <ul
            ref={results}
            aria-label={t("settingsSearch.results")}
            className="space-y-0.5"
          >
            {found.map((setting) => (
              <li key={`${setting.section} ${setting.title}`}>
                <button
                  type="button"
                  onClick={() => onFound(setting)}
                  className="block w-full cursor-pointer rounded-md px-2 py-1.5 text-start transition-colors hover:bg-wash focus:outline-none focus-visible:bg-wash"
                >
                  <span className="block text-[13px] leading-snug">
                    {setting.title}
                  </span>
                  <span className="block text-[12px] text-ink-2">
                    {t(SECTIONS_CONFIG[setting.section].labelKey)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      <ul hidden={query.trim() !== ""} className="space-y-0.5">
        {sectionsIn("settings", settings).map(([id, config]) => {
          const active = activeSection === id;
          return (
            <li key={id}>
              <button
                type="button"
                aria-current={active ? "page" : undefined}
                onClick={() => onSectionChange(id)}
                className={`block w-full cursor-pointer rounded-lg px-2.5 py-1.5 text-start text-sm transition-colors focus:outline-none focus-visible:bg-wash ${
                  active
                    ? "bg-text/[0.08] font-medium text-text"
                    : "text-ink-2 hover:bg-wash hover:text-text"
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
