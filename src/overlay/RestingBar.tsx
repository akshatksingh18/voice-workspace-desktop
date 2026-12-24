import React, { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import type { BarAction, BarView } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { formatKeyCombination } from "@/lib/utils/keyboard";

/** The mouse passes the screen's edge on its way elsewhere all day long. */
const HOVER_MS = 120;

const MENU: { action: BarAction; label: string }[] = [
  { action: "paste_last", label: "overlay.bar.pasteLast" },
  { action: "quick_note", label: "overlay.bar.quickNote" },
  { action: "open_app", label: "overlay.bar.openApp" },
  { action: "hide_for_hour", label: "overlay.bar.hideForHour" },
];

/**
 * The bar between dictations: a small pill. Under the mouse it says what a
 * click does; a right-click, or the dots, opens the menu. Its window grows
 * before it does and shrinks after it, so nothing is ever cut off.
 */
export const RestingBar: React.FC<{ keys: string }> = ({ keys }) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const [view, setView] = useState<BarView>("small");
  const hover = useRef<ReturnType<typeof setTimeout>>(undefined);
  // The last view asked for; an answer to an older request is dropped.
  const asked = useRef<BarView>("small");

  const show = useCallback(async (next: BarView) => {
    clearTimeout(hover.current);
    if (asked.current === next) return;
    asked.current = next;
    if (next === "small") {
      setView(next);
      await commands.setBarView(next);
      return;
    }
    const fits = await commands.setBarView(next);
    if (fits && asked.current === next) setView(next);
  }, []);

  useEffect(() => {
    const close = () => void show("small");
    const root = document.documentElement;
    root.addEventListener("mouseleave", close);
    const unlisten = listen("bar-close", close);
    return () => {
      clearTimeout(hover.current);
      root.removeEventListener("mouseleave", close);
      void unlisten.then((stop) => stop());
    };
  }, [show]);

  const openMenu = (event: React.MouseEvent) => {
    event.preventDefault();
    void show("menu");
  };
  const choose = (action: BarAction) => {
    void show("small");
    void commands.barAction(action);
  };

  if (view === "menu") {
    return (
      <div
        className="rmenu"
        role="menu"
        onContextMenu={(event) => event.preventDefault()}
      >
        {MENU.map(({ action, label }) => (
          <button key={action} role="menuitem" onClick={() => choose(action)}>
            {t(label)}
          </button>
        ))}
      </div>
    );
  }

  if (view === "hint") {
    return (
      <div className="scard compact rhint" onContextMenu={openMenu}>
        <button className="rtalk" onClick={() => void commands.barDictate()}>
          <span className="swork-label">{t("overlay.bar.click")}</span>
          {keys && <kbd>{formatKeyCombination(keys, osType)}</kbd>}
        </button>
        <button
          className="sx"
          aria-label={t("overlay.bar.menu")}
          onClick={openMenu}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true" fill="currentColor">
            <circle cx="3" cy="8" r="1.6" />
            <circle cx="8" cy="8" r="1.6" />
            <circle cx="13" cy="8" r="1.6" />
          </svg>
        </button>
      </div>
    );
  }

  return (
    <button
      className="rpill"
      aria-label={t("overlay.bar.click")}
      onMouseMove={() => {
        clearTimeout(hover.current);
        hover.current = setTimeout(() => void show("hint"), HOVER_MS);
      }}
      onClick={() => void commands.barDictate()}
      onContextMenu={openMenu}
    >
      <i />
    </button>
  );
};
