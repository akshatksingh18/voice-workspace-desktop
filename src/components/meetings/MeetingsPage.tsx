/** Meetings: start one and watch it transcribe, or read a past one. */
import React, { useEffect, useState } from "react";
import { commands, type MeetingStatus } from "@/bindings";
import { LiveMeeting } from "./LiveMeeting";
import { MeetingHome } from "./MeetingHome";
import { PastMeeting } from "./PastMeeting";

type View =
  | { name: "home" }
  | { name: "live"; status: MeetingStatus }
  | { name: "past"; id: number; search?: string };

export const MeetingsPage: React.FC = () => {
  const [view, setView] = useState<View>({ name: "home" });

  // A meeting started before this page opened is still running.
  useEffect(() => {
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
  }, []);

  return (
    <div className="max-w-3xl w-full mx-auto flex-1 min-h-0 flex flex-col">
      {view.name === "home" && (
        <MeetingHome
          onStarted={(meeting) =>
            setView({ name: "live", status: { meeting, paused: false } })
          }
          onOpen={(id, search) => setView({ name: "past", id, search })}
        />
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
          id={view.id}
          search={view.search}
          onClose={() => setView({ name: "home" })}
        />
      )}
    </div>
  );
};
