/** Meetings: start one and watch it transcribe, or read a past one. */
import React, { useEffect, useState } from "react";
import { commands, type MeetingStatus } from "@/bindings";
import { useFolders } from "./FolderMenu";
import { LiveMeeting } from "./LiveMeeting";
import { targetTaken, useOpenTarget } from "@/stores/openTargetStore";
import { MeetingHome } from "./MeetingHome";
import { MeetingTrash } from "./MeetingTrash";
import { PastMeeting, type Look } from "./PastMeeting";

type View =
  | { name: "home" }
  | { name: "trash" }
  | { name: "live"; status: MeetingStatus }
  | { name: "past"; id: number; look?: Look };

export const MeetingsPage: React.FC = () => {
  const [view, setView] = useState<View>({ name: "home" });
  const [folder, setFolder] = useState<number | null>(null);
  const { folders, loose, trashed, reload } = useFolders();
  const target = useOpenTarget((state) => state.target);
  const atHome = view.name === "home";

  // One opened from the search over everything, in place of what was open.
  useEffect(() => {
    if (target?.page !== "meetings") return;
    const { id, search } = target;
    targetTaken();
    setView(
      id === null ? { name: "home" } : { name: "past", id, look: { search } },
    );
  }, [target]);

  // A meeting started before this page opened, or before another was looked up,
  // is still running.
  useEffect(() => {
    if (!atHome) return;
    let open = true;
    commands.currentMeeting().then((result) => {
      if (open && result.status === "ok" && result.data) {
        const status = result.data;
        setView((shown) =>
          shown.name === "home" ? { name: "live", status } : shown,
        );
      }
    });
    return () => {
      open = false;
    };
  }, [atHome]);

  return (
    <div className="w-full max-w-4xl mx-auto flex-1 min-h-0 flex flex-col">
      {view.name === "home" && (
        <MeetingHome
          folder={folder}
          onFolder={setFolder}
          folders={folders}
          loose={loose}
          trashed={trashed}
          reloadFolders={reload}
          onStarted={(status) => setView({ name: "live", status })}
          onOpen={(id, search) =>
            setView({ name: "past", id, look: { search } })
          }
          onTrash={() => setView({ name: "trash" })}
        />
      )}
      {view.name === "trash" && (
        <MeetingTrash onClose={() => setView({ name: "home" })} />
      )}
      {view.name === "live" && (
        <LiveMeeting
          key={view.status.meeting.id}
          status={view.status}
          onEnded={(id) => setView({ name: "past", id })}
        />
      )}
      {view.name === "past" && (
        <PastMeeting
          key={view.id}
          id={view.id}
          look={view.look}
          folders={folders}
          reloadFolders={reload}
          onClose={() => setView({ name: "home" })}
        />
      )}
    </div>
  );
};
