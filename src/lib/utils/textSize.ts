import { getCurrentWebview } from "@tauri-apps/api/webview";
import { create } from "zustand";

/** Sizes of everything in the window, in percent. */
export const TEXT_SIZES = [90, 100, 110, 125, 140];
const NORMAL = 100;

// Kept per computer, not with the settings: it suits this screen.
const STORAGE_KEY = "voice-workspace.text-size";

const stored = () => {
  try {
    const size = Number(localStorage.getItem(STORAGE_KEY));
    return TEXT_SIZES.includes(size) ? size : NORMAL;
  } catch {
    return NORMAL;
  }
};

const show = (size: number) =>
  getCurrentWebview()
    .setZoom(size / 100)
    .catch((e) => console.warn("Failed to set the text size:", e));

interface TextSizeStore {
  size: number;
  setSize: (size: number) => void;
  /** One size up or down, or back to normal. */
  step: (by: 1 | -1 | 0) => void;
}

export const useTextSize = create<TextSizeStore>((set, get) => ({
  size: stored(),
  setSize: (size) => {
    set({ size });
    void show(size);
    try {
      localStorage.setItem(STORAGE_KEY, String(size));
    } catch {
      // Without storage the size only lasts until the app closes.
    }
  },
  step: (by) => {
    const { size, setSize } = get();
    const next = by === 0 ? NORMAL : TEXT_SIZES[TEXT_SIZES.indexOf(size) + by];
    if (next && next !== size) setSize(next);
  },
}));

/** Applies the remembered size when the window opens. */
export const applyStoredTextSize = () => {
  const { size } = useTextSize.getState();
  if (size !== NORMAL) void show(size);
};
