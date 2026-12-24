/** One search over dictations, meetings, notes and settings (Ctrl+K). */
import React, { useEffect, useId, useRef, useState } from "react";
import {
  Mic,
  NotebookPen,
  Settings2,
  Users,
  type LucideIcon,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useDeletedEntries } from "./settings/history/historyDelete";
import { useOsType } from "../hooks/useOsType";
import { useSettings } from "../hooks/useSettings";
import { excerpt } from "../lib/excerpt";
import { findSettings, type FoundSetting } from "../lib/settingsSearch";
import { openTarget, type OpenTarget } from "../stores/openTargetStore";
import { formatDay, formatTime } from "../utils/dateFormat";
import { ok } from "./notes/noteBackend";
import { SECTIONS_CONFIG } from "./Navigation";
import { Dialog } from "./ui/Dialog";
import { Input } from "./ui/Input";

const SEARCH_DELAY_MS = 150;
// Of each kind: the newest ones before anything is typed, then what matches.
const RECENT = 3;
const MATCHES = 5;

interface Found {
  key: string;
  title: string;
  detail: string;
  open: () => void;
}

type Kind = "meetings" | "notes" | "dictation" | "settings";

const KINDS: { kind: Kind; icon: LucideIcon }[] = [
  { kind: "meetings", icon: Users },
  { kind: "notes", icon: NotebookPen },
  { kind: "dictation", icon: Mic },
  { kind: "settings", icon: Settings2 },
];

/** Reads the three kinds at once; one that fails is only left out. */
const read = async (search: string, locale: string, untitled: string) => {
  const limit = search ? MATCHES : RECENT;
  const when = (ms: number) =>
    `${formatDay(ms, locale)}, ${formatTime(ms, locale)}`;
  const go = (target: OpenTarget) => () => openTarget(target);
  const kind = async (find: () => Promise<Found[]>) => {
    try {
      return await find();
    } catch (error) {
      console.error("Failed to search:", error);
      return [];
    }
  };
  const [meetings, notes, dictation] = await Promise.all([
    kind(async () =>
      ok(
        await commands.listMeetings(search || null, null, null, null, 0, limit),
      ).meetings.map((meeting) => ({
        key: `meeting-${meeting.id}`,
        title: meeting.title,
        detail: when(meeting.started_at),
        open: go({
          page: "meetings",
          // One without an end is still running.
          id: meeting.ended_at === null ? null : meeting.id,
          search: search || undefined,
        }),
      })),
    ),
    kind(async () =>
      ok(
        await commands.listNotes(
          { search: search || null, tag: null, trash: false },
          0,
          limit,
        ),
      ).notes.map((note) => ({
        key: `note-${note.id}`,
        title: note.title || untitled,
        detail: [when(note.updated_at), note.preview]
          .filter(Boolean)
          .join(" · "),
        open: go({ page: "notes", id: note.id }),
      })),
    ),
    kind(async () =>
      ok(await commands.getHistoryEntries(null, limit, search || null, false))
        .entries.filter(
          (entry) => !useDeletedEntries.getState().ids.has(entry.id),
        )
        .map((entry) => ({
          key: `dictation-${entry.id}`,
          title: excerpt(
            entry.post_processed_text ||
              entry.transcription_text ||
              entry.title,
            search,
          ),
          detail: [when(entry.timestamp * 1000), entry.app_name]
            .filter(Boolean)
            .join(" · "),
          open: go({ page: "dictation", id: entry.id, search }),
        })),
    ),
  ]);
  return { meetings, notes, dictation };
};

const SearchBody: React.FC<{
  field: React.RefObject<HTMLInputElement>;
  onSetting: (setting: FoundSetting) => void;
  onClose: () => void;
}> = ({ field, onSetting, onClose }) => {
  const { t, i18n } = useTranslation();
  const { settings } = useSettings();
  const os = useOsType();
  const listId = useId();
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{
    search: string;
    kinds: Awaited<ReturnType<typeof read>>;
  } | null>(null);
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const search = query.trim();

  useEffect(() => {
    let open = true;
    const timer = setTimeout(
      async () => {
        const kinds = await read(search, i18n.language, t("notes.untitled"));
        if (!open) return;
        setFound({ search, kinds });
        setAt(0);
      },
      search ? SEARCH_DELAY_MS : 0,
    );
    return () => {
      open = false;
      clearTimeout(timer);
    };
  }, [search, i18n.language, t]);

  const kinds: Record<Kind, Found[]> | null = found && {
    ...found.kinds,
    settings: findSettings(found.search, { settings: settings ?? {}, os }, t)
      .slice(0, MATCHES)
      .map((setting) => ({
        key: `setting-${setting.section}-${setting.title}`,
        title: setting.title,
        detail: t(SECTIONS_CONFIG[setting.section].labelKey),
        open: () => onSetting(setting),
      })),
  };
  const groups = kinds
    ? KINDS.map((group) => ({ ...group, items: kinds[group.kind] })).filter(
        ({ items }) => items.length > 0,
      )
    : [];
  const all = groups.flatMap(({ items }) => items);
  const chosen = all[at];
  const optionId = (item: Found) => `${listId}-${item.key}`;

  const open = (item: Found) => {
    onClose();
    item.open();
  };

  const step = (by: number) => {
    if (all.length === 0) return;
    const next = (at + by + all.length) % all.length;
    setAt(next);
    document
      .getElementById(optionId(all[next]))
      ?.scrollIntoView({ block: "nearest" });
  };

  return (
    <>
      <Input
        ref={field}
        type="search"
        role="combobox"
        className="w-full shrink-0"
        aria-label={t("search.label")}
        aria-expanded={all.length > 0}
        aria-controls={listId}
        aria-activedescendant={chosen && optionId(chosen)}
        placeholder={t("search.placeholder")}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "ArrowDown") step(1);
          else if (event.key === "ArrowUp") step(-1);
          // Only what is listed for these words, not for the ones before.
          else if (event.key === "Enter" && found?.search === search) {
            if (chosen) open(chosen);
          } else return;
          event.preventDefault();
        }}
      />
      <p role="status" className="sr-only">
        {found && search ? t("search.count", { count: all.length }) : ""}
      </p>
      {found && all.length === 0 && (
        <p className="px-2 py-8 text-center text-sm text-ink-2">
          {found.search ? t("search.none") : t("search.nothingYet")}
        </p>
      )}
      <div
        ref={list}
        id={listId}
        role="listbox"
        aria-label={t("search.results")}
        className="-mx-2 mt-2 min-h-0 overflow-y-auto"
      >
        {groups.map(({ kind, icon: Icon, items }) => (
          <div key={kind} role="group" aria-label={t(`sections.${kind}`)}>
            <p
              aria-hidden="true"
              className="px-2 pb-1 pt-2.5 text-[13px] font-medium text-ink-2"
            >
              {t(`sections.${kind}`)}
            </p>
            {items.map((item) => (
              <div
                key={item.key}
                id={optionId(item)}
                role="option"
                aria-selected={item === chosen}
                onClick={() => open(item)}
                onMouseMove={() => setAt(all.indexOf(item))}
                className={`flex cursor-pointer items-center gap-3 rounded-lg px-2 py-1.5 ${
                  item === chosen ? "bg-text/[0.08]" : ""
                }`}
              >
                <Icon
                  className="h-4 w-4 shrink-0 text-ink-3"
                  aria-hidden="true"
                />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-sm">{item.title}</span>
                  <span className="block truncate text-[12px] text-ink-2">
                    {item.detail}
                  </span>
                </span>
              </div>
            ))}
          </div>
        ))}
      </div>
    </>
  );
};

export const SearchEverything: React.FC<{
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSetting: (setting: FoundSetting) => void;
}> = ({ open, onOpenChange, onSetting }) => {
  const { t } = useTranslation();
  const field = useRef<HTMLInputElement>(null);
  return (
    <Dialog
      open={open}
      title={t("search.title")}
      closeLabel={t("search.close")}
      onOpenChange={onOpenChange}
      initialFocusRef={field}
      className="h-[540px]"
      contentClassName="flex flex-1 flex-col"
      contentFades={false}
    >
      <SearchBody
        field={field}
        onSetting={onSetting}
        onClose={() => onOpenChange(false)}
      />
    </Dialog>
  );
};
