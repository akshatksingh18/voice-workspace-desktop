import { create } from "zustand";

/** Something found by the search over everything, for its page to open. */
export type OpenTarget =
  | { page: "dictation"; id: number; search: string }
  /** Without an id, the meeting that is running. */
  | { page: "meetings"; id: number | null; search?: string }
  | { page: "notes"; id: number };

/** Waits here until its page has taken it, which may first have to open. */
export const useOpenTarget = create<{ target: OpenTarget | null }>(() => ({
  target: null,
}));

export const openTarget = (target: OpenTarget) =>
  useOpenTarget.setState({ target });

export const targetTaken = () => useOpenTarget.setState({ target: null });
