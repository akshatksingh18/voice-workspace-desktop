/** The button that moves a meeting into a folder, and the list it opens. */
import React, { useCallback, useEffect, useRef, useState } from "react";
import { Check, Folder, FolderInput, Plus } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type MeetingFolder } from "@/bindings";
import { errorText, ok } from "../notes/noteBackend";

/** The folders, and a way to read them again after a change. */
export const useFolders = () => {
  const [folders, setFolders] = useState<MeetingFolder[]>([]);
  const request = useRef(0);

  // Meetings work without them, so a failure only leaves them out.
  const reload = useCallback(async () => {
    const current = ++request.current;
    const found = await commands.listMeetingFolders();
    if (current !== request.current) return;
    if (found.status === "ok") setFolders(found.data);
    else console.error("Failed to load meeting folders:", found.error);
  }, []);

  // The list of meetings reads them when it opens.
  useEffect(
    () => () => {
      request.current++;
    },
    [],
  );

  return { folders, reload };
};

export const FolderNameField: React.FC<{
  label: string;
  initial?: string;
  onSave: (name: string) => void;
  onCancel: () => void;
  className?: string;
}> = ({ label, initial = "", onSave, onCancel, className = "" }) => {
  const [name, setName] = useState(initial);
  return (
    <input
      autoFocus
      value={name}
      maxLength={60}
      onChange={(event) => setName(event.target.value)}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return;
        if (event.key === "Enter" && name.trim()) onSave(name.trim());
        if (event.key === "Escape") {
          event.stopPropagation();
          onCancel();
        }
      }}
      onBlur={onCancel}
      placeholder={label}
      aria-label={label}
      className={`min-w-0 rounded-md border border-line-strong bg-background px-2 py-1 text-sm focus:border-logo-primary focus:outline-none ${className}`}
    />
  );
};

const item =
  "flex w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-start text-sm transition-colors hover:bg-wash focus:outline-none focus-visible:bg-wash";

export const FolderMenu: React.FC<{
  meetingId: number;
  folder: number | null;
  folders: MeetingFolder[];
  onMoved: (folder: number | null) => void;
  /** Shows the folder's name on the button, not only its icon. */
  named?: boolean;
}> = ({ meetingId, folder, folders, onMoved, named = false }) => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [adding, setAdding] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const current = folders.find((other) => other.id === folder);

  const close = () => {
    setOpen(false);
    setAdding(false);
  };

  useEffect(() => {
    if (!open) return;
    const outside = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) close();
    };
    document.addEventListener("mousedown", outside);
    return () => document.removeEventListener("mousedown", outside);
  }, [open]);

  const move = async (find: () => Promise<number | null>) => {
    close();
    button.current?.focus();
    try {
      const wanted = await find();
      if (wanted === folder) return;
      ok(await commands.fileMeeting(meetingId, wanted));
      onMoved(wanted);
    } catch (error) {
      toast.error(t("meetings.failed", { error: errorText(error) }));
    }
  };

  return (
    <div
      ref={root}
      className="relative shrink-0"
      onKeyDown={(event) => {
        if (event.key === "Escape" && open) {
          event.stopPropagation();
          close();
          button.current?.focus();
        }
      }}
    >
      <button
        ref={button}
        type="button"
        aria-label={t("meetings.folders.move")}
        title={t("meetings.folders.move")}
        aria-expanded={open}
        onClick={() => (open ? close() : setOpen(true))}
        className={`flex cursor-pointer items-center gap-1.5 rounded-md p-1.5 text-xs text-ink-3 transition-colors hover:bg-wash hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
          named ? "px-2" : ""
        }`}
      >
        {current ? (
          <Folder className="h-4 w-4" aria-hidden="true" />
        ) : (
          <FolderInput className="h-4 w-4" aria-hidden="true" />
        )}
        {named && (
          <span className="max-w-40 truncate">
            {current?.name ?? t("meetings.folders.add")}
          </span>
        )}
      </button>
      {open && (
        <div
          role="group"
          aria-label={t("meetings.folders.move")}
          className={`absolute top-full z-30 mt-1 w-60 rounded-xl border border-line-strong bg-background p-1.5 shadow-lg ${
            named ? "start-0" : "end-0"
          }`}
        >
          <div className="max-h-56 overflow-y-auto">
            {folders.map((other) => (
              <button
                key={other.id}
                type="button"
                aria-pressed={other.id === folder}
                onClick={() => move(async () => other.id)}
                className={item}
              >
                <Folder
                  className="h-4 w-4 shrink-0 text-ink-3"
                  aria-hidden="true"
                />
                <span className="min-w-0 flex-1 truncate">{other.name}</span>
                {other.id === folder && (
                  <Check className="h-4 w-4 shrink-0" aria-hidden="true" />
                )}
              </button>
            ))}
          </div>
          {adding ? (
            <FolderNameField
              label={t("meetings.folders.name")}
              onSave={(name) =>
                move(
                  async () => ok(await commands.createMeetingFolder(name)).id,
                )
              }
              onCancel={() => setAdding(false)}
              className="w-full"
            />
          ) : (
            <button
              type="button"
              onClick={() => setAdding(true)}
              className={item}
            >
              <Plus
                className="h-4 w-4 shrink-0 text-ink-3"
                aria-hidden="true"
              />
              {t("meetings.folders.new")}
            </button>
          )}
          {current && (
            <button
              type="button"
              onClick={() => move(async () => null)}
              className={`${item} mt-1 border-t border-line text-ink-2`}
            >
              {t("meetings.folders.takeOut", { name: current.name })}
            </button>
          )}
        </div>
      )}
    </div>
  );
};
