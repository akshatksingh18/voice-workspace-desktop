import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { commands } from "@/bindings";
import type { TimerList } from "@/bindings";

const NONE: TimerList = { running: [], ringing: null };

/** The spoken timers, and the time now while one of them runs. */
export const useTimers = () => {
  const [timers, setTimers] = useState(NONE);
  const [now, setNow] = useState(Date.now);

  useEffect(() => {
    let gone = false;
    const read = () =>
      commands
        .timers()
        .then((list) => {
          if (gone) return;
          setNow(Date.now());
          setTimers(list);
        })
        .catch((error) => console.error("Could not read the timers:", error));
    const unlisten = listen("timers-changed", read);
    void unlisten.then(read);
    return () => {
      gone = true;
      void unlisten.then((stop) => stop());
    };
  }, []);

  const running = timers.running.length > 0;
  useEffect(() => {
    if (!running) return;
    // Twice a second, or a second is skipped now and then.
    const id = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(id);
  }, [running]);

  return { ...timers, now };
};
