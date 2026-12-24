/** The notes, pinned ones and then the newest change first: search, tags and the trash. */
import React, { useCallback, useEffect, useRef, useState } from "react";
import { Download, Pin, Plus, Undo2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  commands,
  events,
  type NoteFilter,
  type NoteSummary,
} from "@/bindings";
import { formatDateTime } from "@/utils/dateFormat";
import { useUndone } from "@/lib/utils/undoToast";
import { Alert } from "../ui/Alert";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { IconButton } from "./IconButton";
import { errorText, ok } from "./noteBackend";
import { Chip } from "./TagField";

const PAGE_SIZE = 30;
const SEARCH_DELAY_MS = 200;

const NoteRow: React.FC<{
  note: NoteSummary;
  onOpen: () => void;
  /** Not for a note in the trash. */
  onPin?: () => void;
  /** Only for a note in the trash. */
  onRestore?: () => void;
}> = ({ note, onOpen, onPin, onRestore }) => {
  const { t, i18n } = useTranslation();
  const date = formatDateTime(
    String(Math.floor(note.updated_at / 1000)),
    i18n.language,
  );
  // An untitled note is known by how its text starts.
  const heading = note.title || note.preview || t("notes.untitled");
  const preview = note.title ? note.preview : "";

  return (
    <div className="flex items-start">
      <button
        type="button"
        onClick={onOpen}
        className="block min-w-0 flex-1 cursor-pointer px-4 py-2.5 text-start transition-colors hover:bg-wash focus:outline-none focus-visible:bg-wash"
      >
        <span className="flex items-baseline justify-between gap-3">
          <span className="truncate text-sm font-semibold">{heading}</span>
          <span className="shrink-0 font-display text-[13px] text-ink-2">
            {date}
          </span>
        </span>
        {preview && (
          <span className="mt-0.5 block truncate text-sm text-ink-2">
            {preview}
          </span>
        )}
        {note.tags.length > 0 && (
          <span className="mt-1.5 flex flex-wrap gap-1.5">
            {note.tags.map((tag) => (
              <span
                key={tag}
                className="rounded-md border border-line-strong px-2 text-xs text-ink-2"
              >
                {tag}
              </span>
            ))}
          </span>
        )}
      </button>
      {onRestore && (
        <div className="shrink-0 pe-2 pt-1.5">
          <IconButton
            label={t("notes.restoreNote", { title: heading })}
            onClick={onRestore}
          >
            <Undo2 className="h-4 w-4" aria-hidden="true" />
          </IconButton>
        </div>
      )}
      {onPin && (
        <div className="shrink-0 pe-2 pt-1.5">
          <IconButton
            label={t(note.pinned ? "notes.unpin" : "notes.pin")}
            pressed={note.pinned}
            onClick={onPin}
          >
            <Pin
              className={`h-4 w-4 ${note.pinned ? "fill-current text-logo-primary" : ""}`}
              aria-hidden="true"
            />
          </IconButton>
        </div>
      )}
    </div>
  );
};

interface NoteListProps {
  filter: NoteFilter;
  onFilter: (filter: NoteFilter) => void;
  onOpen: (id: number) => void;
  onNew: () => void;
}

export const NoteList: React.FC<NoteListProps> = ({
  filter,
  onFilter,
  onOpen,
  onNew,
}) => {
  const { t } = useTranslation();
  const [search, setSearch] = useState(filter.search ?? "");
  const undone = useUndone((state) => state.undone);
  const [notes, setNotes] = useState<NoteSummary[]>([]);
  /** How many notes emptying the trash deletes, while it asks. */
  const [asking, setAsking] = useState<number | null>(null);
  const [tags, setTags] = useState<string[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [state, setState] = useState<"loading" | "ready" | "failed">("loading");
  const scrollRef = useRef<HTMLDivElement>(null);
  const sentinelRef = useRef<HTMLDivElement>(null);
  /** The newest request; an older one's answer is dropped. */
  const request = useRef(0);

  const load = useCallback(
    async (offset: number) => {
      const current = ++request.current;
      try {
        const [page, known] = await Promise.all([
          commands.listNotes(filter, offset, PAGE_SIZE).then(ok),
          offset === 0 ? commands.listNoteTags().then(ok) : null,
        ]);
        if (current !== request.current) return;
        setNotes((shown) => {
          if (offset === 0) return page.notes;
          const ids = new Set(shown.map((note) => note.id));
          return [...shown, ...page.notes.filter((note) => !ids.has(note.id))];
        });
        if (known) setTags(known);
        setHasMore(page.has_more);
        setState("ready");
      } catch (error) {
        if (current !== request.current) return;
        console.error("Failed to load notes:", error);
        setState("failed");
      }
    },
    [filter],
  );

  useEffect(() => {
    load(0);
    return () => {
      request.current++;
    };
  }, [load, undone]);

  // A dictation can land in a note while the list is open.
  useEffect(() => {
    const unlisten = events.noteDictatedEvent.listen(() => load(0));
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [load]);

  useEffect(() => {
    const wanted = search.trim() || null;
    if (wanted === filter.search) return;
    const timer = setTimeout(
      () => onFilter({ ...filter, search: wanted }),
      SEARCH_DELAY_MS,
    );
    return () => clearTimeout(timer);
  }, [search, filter, onFilter]);

  // The last note with the chosen tag may have just lost it.
  useEffect(() => {
    if (state === "ready" && filter.tag && !tags.includes(filter.tag)) {
      onFilter({ ...filter, tag: null });
    }
  }, [state, tags, filter, onFilter]);

  useEffect(() => {
    const sentinel = sentinelRef.current;
    if (!sentinel || !hasMore) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) load(notes.length);
      },
      { root: scrollRef.current, rootMargin: "200px" },
    );
    observer.observe(sentinel);
    return () => observer.disconnect();
  }, [hasMore, load, notes.length]);

  const pin = async (note: NoteSummary) => {
    try {
      ok(await commands.pinNote(note.id, !note.pinned));
      await load(0);
    } catch (error) {
      toast.error(t("notes.failed", { error: errorText(error) }));
    }
  };

  const restore = async (note: NoteSummary) => {
    try {
      ok(await commands.restoreNote(note.id));
      toast.success(t("notes.restored"));
    } catch (error) {
      toast.error(t("notes.failed", { error: errorText(error) }));
    }
    await load(0);
  };

  const askEmptyTrash = async () => {
    try {
      setAsking(ok(await commands.countTrashedNotes()));
    } catch (error) {
      toast.error(t("notes.failed", { error: errorText(error) }));
    }
  };

  const emptyTrash = async () => {
    const expected = asking ?? 0;
    setAsking(null);
    try {
      if (!ok(await commands.emptyNotesTrash(expected))) {
        toast.error(t("notes.trashChanged"));
      }
    } catch (error) {
      toast.error(t("notes.failed", { error: errorText(error) }));
    }
    await load(0);
  };

  const exportAll = async () => {
    try {
      const count = ok(await commands.exportAllNotes());
      if (count !== null) toast.success(t("notes.exportedAll", { count }));
    } catch (error) {
      toast.error(t("notes.exportAllFailed", { error: errorText(error) }));
    }
  };

  const emptyText =
    filter.search || filter.tag
      ? t("notes.noMatch")
      : filter.trash
        ? t("notes.trashEmpty")
        : t("notes.empty");

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex items-center gap-2">
        <input
          type="search"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          placeholder={t("notes.search")}
          aria-label={t("notes.search")}
          className="min-w-0 flex-1 rounded-lg border border-line-strong bg-background px-3 py-1.5 text-sm focus:border-logo-primary focus:outline-none"
        />
        <Button
          onClick={exportAll}
          variant="secondary"
          size="sm"
          title={t("notes.exportAllHint")}
          className="flex items-center gap-2"
        >
          <Download className="h-4 w-4" aria-hidden="true" />
          <span>{t("notes.exportAll")}</span>
        </Button>
        <Button
          onClick={onNew}
          variant="primary"
          size="sm"
          className="flex items-center gap-2"
        >
          <Plus className="h-4 w-4" aria-hidden="true" />
          <span>{t("notes.new")}</span>
        </Button>
      </div>
      <div className="flex flex-wrap gap-1.5">
        {tags.map((tag) => (
          <Chip
            key={tag}
            on={filter.tag === tag}
            onClick={() =>
              onFilter({ ...filter, tag: filter.tag === tag ? null : tag })
            }
          >
            {tag}
          </Chip>
        ))}
        <Chip
          on={filter.trash}
          onClick={() =>
            onFilter({ ...filter, tag: null, trash: !filter.trash })
          }
        >
          {t("notes.trash")}
        </Chip>
        {filter.trash && !filter.search && notes.length > 0 && (
          <Button
            variant="danger-ghost"
            size="sm"
            className="ms-auto"
            onClick={askEmptyTrash}
          >
            {t("notes.emptyTrash")}
          </Button>
        )}
      </div>
      {state === "failed" ? (
        <>
          <Alert variant="error">{t("notes.loadFailed")}</Alert>
          <div>
            <Button variant="secondary" size="sm" onClick={() => load(0)}>
              {t("notes.tryAgain")}
            </Button>
          </div>
        </>
      ) : (
        state === "ready" && (
          <div ref={scrollRef} className="sheet min-h-0 overflow-y-auto">
            {notes.length === 0 ? (
              <p className="p-6 text-center text-sm text-ink-2">{emptyText}</p>
            ) : (
              <div className="divide-y divide-line">
                {notes.map((note) => (
                  <NoteRow
                    key={note.id}
                    note={note}
                    onOpen={() => onOpen(note.id)}
                    onPin={filter.trash ? undefined : () => pin(note)}
                    onRestore={filter.trash ? () => restore(note) : undefined}
                  />
                ))}
              </div>
            )}
            <div ref={sentinelRef} className="h-px" />
          </div>
        )
      )}
      <Dialog
        open={asking !== null}
        title={t("notes.emptyTitle", { count: asking ?? 0 })}
        closeLabel={t("notes.cancel")}
        onOpenChange={(open) => {
          if (!open) setAsking(null);
        }}
        footer={
          <>
            <Button variant="secondary" onClick={() => setAsking(null)}>
              {t("notes.cancel")}
            </Button>
            <Button variant="danger" onClick={emptyTrash}>
              {t("notes.deleteForever")}
            </Button>
          </>
        }
      >
        <p className="text-sm text-ink-2">{t("notes.emptyBody")}</p>
      </Dialog>
    </div>
  );
};
