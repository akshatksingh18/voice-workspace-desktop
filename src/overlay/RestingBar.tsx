import React, { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import type { AudioDevice, BarAction, BarView, WakeState } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { useTimers } from "@/hooks/useTimers";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import { formatCountdown } from "@/utils/dateFormat";

/** The mouse passes the screen's edge on its way elsewhere all day long. */
const HOVER_MS = 120;
/** A click may shake a little; more than this is a drag. */
const DRAG_PX = 5;

const MENU: { action: BarAction; label: string }[] = [
  { action: "paste_last", label: "overlay.bar.pasteLast" },
  { action: "quick_note", label: "overlay.bar.quickNote" },
  { action: "open_app", label: "overlay.bar.openApp" },
  { action: "hide_for_hour", label: "overlay.bar.hideForHour" },
];

/** The system's default has a name in the list and none in the settings. */
const micId = (name: string) =>
  name.toLowerCase() === "default" ? "default" : name;

/** Whether "Hey Bhoji" is on, and whether the microphone is open for it. */
const useWake = () => {
  const [wake, setWake] = useState<WakeState>({ on: false, listening: false });
  useEffect(() => {
    const read = () =>
      commands
        .wakeState()
        .then(setWake)
        .catch((error) => console.error("Could not read the state:", error));
    const unlisten = listen("wake-changed", read);
    void unlisten.then(read);
    return () => void unlisten.then((stop) => stop());
  }, []);
  return wake;
};

/** Whether the notch at the top of the screen already shows the timers. */
const useNotch = () => {
  const [on, setOn] = useState(true);
  useEffect(() => {
    const read = () =>
      commands.getAppSettings().then((settings) => {
        if (settings.status === "ok") {
          setOn(settings.data.notch_enabled ?? true);
        }
      });
    const unlisten = listen("settings-changed", read);
    void unlisten.then(read);
    return () => void unlisten.then((stop) => stop());
  }, []);
  return on;
};

/**
 * The pill itself; it shows what is left of the next timer when the notch does
 * not, and a dot while the microphone is open for the wake phrase.
 */
const PillFace: React.FC<{ listening: boolean }> = ({ listening }) => {
  const { running, now } = useTimers();
  const notch = useNotch();
  const next = running.find((one) => one.text === null);
  const ear = listening ? "ear" : "";
  if (!next || notch) return <i className={ear} />;
  return <i className={`time ${ear}`}>{formatCountdown(next.ends_at - now)}</i>;
};

/**
 * The bar between dictations: a small pill. Under the mouse it says what a
 * click does; a right-click, or the dots, opens the menu. Dragged, it slides
 * along the screen's edge. Its window grows before it does and shrinks after
 * it, so nothing is ever cut off.
 */
export const RestingBar: React.FC<{ keys: string; microphone: string }> = ({
  keys,
  microphone,
}) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const wake = useWake();
  const [view, setView] = useState<BarView>("small");
  const [devices, setDevices] = useState<AudioDevice[]>([]);
  const [chosen, setChosen] = useState(micId(microphone));
  const hover = useRef<ReturnType<typeof setTimeout>>(undefined);
  // The last view asked for; an answer to an older request is dropped.
  const asked = useRef<BarView>("small");
  // Where the button went down, and whether the mouse has moved since.
  const pressed = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  // One move at a time; the newest place is all that counts.
  const moving = useRef(false);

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
    const close = () => {
      if (!pressed.current?.moved) void show("small");
    };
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
  const openMicrophones = async () => {
    const found = await commands.getAvailableMicrophones();
    // The mouse may have left while Windows made the list.
    if (found.status !== "ok" || asked.current !== "menu") return;
    setDevices(found.data);
    void show("microphones");
  };
  const chooseMicrophone = (name: string) => {
    const id = micId(name);
    setChosen(id);
    void show("small");
    void commands.setSelectedMicrophone(id);
  };

  const press = (event: React.PointerEvent) => {
    if (event.button !== 0) return;
    clearTimeout(hover.current);
    pressed.current = { x: event.screenX, y: event.screenY, moved: false };
  };
  const move = (event: React.PointerEvent<HTMLElement>) => {
    const from = pressed.current;
    if (!from) return;
    if (!from.moved) {
      const far = Math.hypot(event.screenX - from.x, event.screenY - from.y);
      if (far < DRAG_PX) return;
      from.moved = true;
      event.currentTarget.setPointerCapture(event.pointerId);
    }
    if (moving.current) return;
    moving.current = true;
    void commands.dragBar(false).finally(() => {
      moving.current = false;
    });
  };
  const release = () => {
    if (pressed.current?.moved) void commands.dragBar(true);
    pressed.current = null;
  };
  // Only the pill and its hint move; a menu is for clicking.
  const drag = {
    onPointerDown: press,
    onPointerMove: move,
    onPointerUp: release,
    onPointerCancel: release,
  };

  if (view === "microphones") {
    return (
      <div className="rmenu rlist" role="menu">
        {devices.map((device) => {
          const id = micId(device.name);
          return (
            <button
              key={device.index}
              role="menuitemradio"
              aria-checked={id === chosen}
              onClick={() => chooseMicrophone(device.name)}
            >
              <span className="rname">
                {id === "default" ? t("overlay.bar.defaultMic") : device.name}
              </span>
              <span className="rtick" aria-hidden="true">
                {id === chosen ? "✓" : ""}
              </span>
            </button>
          );
        })}
      </div>
    );
  }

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
        {wake.on && (
          <button role="menuitem" onClick={() => choose("stop_listening")}>
            {t("overlay.bar.stopListening")}
          </button>
        )}
        <button role="menuitem" onClick={() => void openMicrophones()}>
          <span>{t("overlay.bar.microphone")}</span>
          <span className="rname rnow">
            {chosen === "default" ? t("overlay.bar.defaultMic") : chosen}
          </span>
        </button>
      </div>
    );
  }

  if (view === "hint") {
    return (
      <div className="scard compact rhint" onContextMenu={openMenu} {...drag}>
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
    // A drag captures the mouse here, so the pill inside is not clicked.
    <div className="rgrip" {...drag}>
      <button
        className="rpill"
        aria-label={t(
          wake.listening ? "overlay.bar.listening" : "overlay.bar.click",
        )}
        onMouseMove={() => {
          clearTimeout(hover.current);
          if (pressed.current) return;
          hover.current = setTimeout(() => void show("hint"), HOVER_MS);
        }}
        onClick={() => void commands.barDictate()}
        onContextMenu={openMenu}
      >
        <PillFace listening={wake.listening} />
      </button>
    </div>
  );
};
