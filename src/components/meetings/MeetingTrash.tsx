/** The meetings in the trash: put one back, or delete it for good. */
import React, { useCallback, useEffect, useState } from "react";
import { ArrowLeft, Trash2, Undo2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type TrashedMeeting } from "@/bindings";
import { formatDateTime, formatDay } from "@/utils/dateFormat";
import { Alert } from "../ui/Alert";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { IconButton } from "../notes/IconButton";
import { ok } from "../notes/noteBackend";
import { duration } from "./meetingTranscript";
import { useUndone } from "@/lib/utils/undoToast";
import { failed } from "./meetingUndo";

export const MeetingTrash: React.FC<{ onClose: () => void }> = ({
  onClose,
}) => {
  const { t, i18n } = useTranslation();
  const undone = useUndone((state) => state.undone);
  const [meetings, setMeetings] = useState<TrashedMeeting[] | null>(null);
  const [broken, setBroken] = useState(false);
  /** The meetings waiting for a yes before they are deleted for good. */
  const [asking, setAsking] = useState<TrashedMeeting[] | null>(null);

  const load = useCallback(async () => {
    try {
      setMeetings(ok(await commands.listTrashedMeetings()));
      setBroken(false);
    } catch (error) {
      console.error("Failed to load the meetings trash:", error);
      setBroken(true);
    }
  }, []);

  useEffect(() => {
    load();
  }, [load, undone]);

  const restore = async (meeting: TrashedMeeting) => {
    try {
      ok(await commands.restoreMeetings([meeting.id]));
      toast.success(t("meetings.trash.restored"));
    } catch (error) {
      failed(error);
    }
    load();
  };

  const remove = async () => {
    const ids = (asking ?? []).map(({ id }) => id);
    setAsking(null);
    try {
      ok(await commands.deleteTrashedMeetings(ids));
    } catch (error) {
      failed(error);
    }
    load();
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex min-h-8 items-center gap-1">
        <IconButton label={t("meetings.back")} onClick={onClose}>
          <ArrowLeft className="h-4 w-4" aria-hidden="true" />
        </IconButton>
        <h3 className="min-w-0 flex-1 font-display text-[18px] font-semibold leading-snug">
          {t("meetings.trash.title")}
        </h3>
        {meetings && meetings.length > 0 && (
          <Button
            variant="danger-ghost"
            size="sm"
            onClick={() => setAsking(meetings)}
          >
            {t("meetings.trash.empty")}
          </Button>
        )}
      </div>
      {broken ? (
        <>
          <Alert variant="error">{t("meetings.loadFailed")}</Alert>
          <div>
            <Button variant="secondary" size="sm" onClick={load}>
              {t("meetings.tryAgain")}
            </Button>
          </div>
        </>
      ) : meetings?.length === 0 ? (
        <p className="sheet p-6 text-center text-sm text-ink-2">
          {t("meetings.trash.nothing")}
        </p>
      ) : (
        meetings && (
          <ul
            aria-label={t("meetings.trash.title")}
            className="sheet divide-y divide-line"
          >
            {meetings.map((meeting) => (
              <li
                key={meeting.id}
                className="flex items-center gap-2 py-2.5 pe-2 ps-4"
              >
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-sm font-semibold">
                    {meeting.title}
                  </span>
                  <span className="mt-0.5 block text-[13px] text-ink-2">
                    {formatDateTime(
                      String(Math.floor(meeting.started_at / 1000)),
                      i18n.language,
                    )}
                    {meeting.ended_at !== null &&
                      ` · ${duration(meeting.ended_at - meeting.started_at)}`}
                    {" · "}
                    {t("meetings.trash.when", {
                      day: formatDay(meeting.deleted_at, i18n.language),
                    })}
                  </span>
                </span>
                <Button
                  variant="secondary"
                  size="sm"
                  className="flex items-center gap-1.5"
                  onClick={() => restore(meeting)}
                >
                  <Undo2 className="h-4 w-4" aria-hidden="true" />
                  <span>{t("meetings.trash.restore")}</span>
                </Button>
                <IconButton
                  label={t("meetings.trash.deleteForever")}
                  onClick={() => setAsking([meeting])}
                >
                  <Trash2 className="h-4 w-4" aria-hidden="true" />
                </IconButton>
              </li>
            ))}
          </ul>
        )
      )}
      <Dialog
        open={asking !== null}
        title={t("meetings.trash.deleteTitle", { count: asking?.length ?? 0 })}
        closeLabel={t("meetings.cancel")}
        onOpenChange={(open) => {
          if (!open) setAsking(null);
        }}
        footer={
          <>
            <Button variant="secondary" onClick={() => setAsking(null)}>
              {t("meetings.cancel")}
            </Button>
            <Button variant="danger" onClick={remove}>
              {t("meetings.trash.deleteForever")}
            </Button>
          </>
        }
      >
        <p className="text-sm text-ink-2">{t("meetings.trash.deleteBody")}</p>
      </Dialog>
    </div>
  );
};
