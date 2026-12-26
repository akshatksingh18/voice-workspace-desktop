import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import {
  Pause,
  Play,
  SkipBack,
  SkipForward,
  Square,
  Timer,
} from "lucide-react";
import { commands, type Control, type Playing } from "@/bindings";
import { useTimers } from "@/hooks/useTimers";
import {
  formatCountdown,
  formatLength,
  formatWhen,
  roundLateness,
} from "@/utils/dateFormat";
import "./Notch.css";

/** The mouse passes on its way to a browser's tabs all day long. */
const HOVER_MS = 250;
const CLOSE_MS = 250;

const Bars: React.FC<{ still: boolean }> = ({ still }) => (
  <span className={`no-bars ${still ? "still" : ""}`} aria-hidden="true">
    <i />
    <i />
    <i />
  </span>
);

const Round: React.FC<{
  control: Control;
  label: string;
  disabled?: boolean;
  children: React.ReactNode;
}> = ({ control, label, disabled, children }) => (
  <button
    type="button"
    className="no-round"
    aria-label={label}
    title={label}
    disabled={disabled}
    onClick={() => commands.notchControl(control)}
  >
    {children}
  </button>
);

/**
 * A tab at the top of the screen: what plays and what is left of the next
 * timer. The mouse over it opens the rest; something that rings shows by
 * itself. The app makes the window as large as this says it is.
 */
export const Notch: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { running, ringing, now } = useTimers();
  const [playing, setPlaying] = useState<Playing | null>(null);
  const [items, setItems] = useState<string[]>([]);
  const [open, setOpen] = useState(false);
  const [, measure] = useState(0);
  const tab = useRef<HTMLDivElement>(null);
  const size = useRef("");
  const hover = useRef<ReturnType<typeof setTimeout>>(undefined);

  useEffect(() => {
    const read = () => commands.notchPlaying().then(setPlaying);
    const changed = listen("notch-changed", read);
    void changed.then(read);
    const closed = listen("notch-close", () => setOpen(false));
    return () => {
      clearTimeout(hover.current);
      void changed.then((stop) => stop());
      void closed.then((stop) => stop());
    };
  }, []);

  // On a screen with another scale the same page has other pixels.
  useEffect(() => {
    const again = () => measure((count) => count + 1);
    addEventListener("resize", again);
    return () => removeEventListener("resize", again);
  }, []);

  // The list may have changed since it was last open.
  useEffect(() => {
    if (open) void commands.notchItems().then(setItems);
  }, [open]);

  // Every time, because anything on it can change its size.
  useLayoutEffect(() => {
    const box = tab.current?.getBoundingClientRect();
    const pixels = (length = 0) => Math.ceil(length * devicePixelRatio);
    const [width, height] = [pixels(box?.width), pixels(box?.height)];
    if (size.current === `${width} ${height}`) return;
    size.current = `${width} ${height}`;
    void commands.notchFit(width, height);
  });

  const next = running.find((one) => one.text === null);
  const when = (ms: number) => formatWhen(ms, i18n.language);
  const length = (ms: number) => formatLength(ms, i18n.language);

  if (ringing) {
    const { ends_at, length_ms, late_ms, text } = ringing;
    const late = late_ms === null ? "" : length(roundLateness(late_ms));
    const suffix = late ? "late" : "now";
    return (
      <div ref={tab} className="no-tab open on-band" role="alert">
        {text && (
          <p className="no-quiet">
            {t(`overlay.timeUp.reminder.${suffix}`, {
              at: when(ends_at),
              late,
            })}
          </p>
        )}
        <p className="no-rings">
          {text ||
            (text === ""
              ? t(`overlay.timeUp.alarmAt.${suffix}`, {
                  at: when(ends_at),
                  late,
                })
              : t(`overlay.timeUp.${suffix}`, {
                  length: length(length_ms),
                  late,
                }))}
        </p>
        <div className="no-buttons">
          <button type="button" onClick={() => commands.answerTimer(true)}>
            {t(text === null ? "overlay.timeUp.more" : "overlay.timeUp.later")}
          </button>
          <button
            type="button"
            className="primary"
            onClick={() => commands.answerTimer(false)}
          >
            {t("overlay.timeUp.stop")}
          </button>
        </div>
      </div>
    );
  }

  if (!playing && !next) return null;

  const wait = (to: boolean, ms: number) => {
    clearTimeout(hover.current);
    hover.current = setTimeout(() => setOpen(to), ms);
  };
  const mouse = {
    onMouseEnter: () => wait(true, HOVER_MS),
    onMouseLeave: () => wait(false, CLOSE_MS),
  };

  if (!open) {
    return (
      <div ref={tab} className="no-tab on-band" {...mouse}>
        {playing ? (
          <>
            <Bars still={playing.paused} />
            <span className="no-title">{playing.title}</span>
          </>
        ) : (
          <Timer size={14} aria-hidden="true" />
        )}
        {playing && next && <span className="no-line" />}
        {next && (
          <span className="no-time">{formatCountdown(next.ends_at - now)}</span>
        )}
      </div>
    );
  }

  return (
    <div ref={tab} className="no-tab open on-band" {...mouse}>
      {playing && (
        <section className="no-player">
          <Bars still={playing.paused} />
          <div className="no-song">
            <p>{playing.title}</p>
            {playing.artist && <p className="no-quiet">{playing.artist}</p>}
          </div>
          <Round
            control="previous"
            label={t("notch.previous")}
            disabled={!playing.can_previous}
          >
            <SkipBack size={14} fill="currentColor" />
          </Round>
          {playing.paused ? (
            <Round control="play" label={t("notch.play")}>
              <Play size={14} fill="currentColor" />
            </Round>
          ) : (
            <Round control="pause" label={t("notch.pause")}>
              <Pause size={14} fill="currentColor" />
            </Round>
          )}
          <Round
            control="next"
            label={t("notch.next")}
            disabled={!playing.can_next}
          >
            <SkipForward size={14} fill="currentColor" />
          </Round>
        </section>
      )}
      {running.length > 0 && (
        <section>
          {running.map((one, place) => (
            <p key={`${one.ends_at} ${place}`} className="no-row">
              <span>
                {one.text === null
                  ? t("notch.timer", { length: length(one.length_ms) })
                  : one.text || t("overlay.timeUp.alarm")}
              </span>
              {one.text === null ? (
                <span className="no-time">
                  {formatCountdown(one.ends_at - now)}
                </span>
              ) : (
                <span className="no-quiet">{when(one.ends_at)}</span>
              )}
            </p>
          ))}
        </section>
      )}
      {items.length > 0 && (
        <section>
          {items.map((item, place) => (
            <button
              key={`${item} ${place}`}
              type="button"
              className="no-item"
              aria-label={t("notch.done", { item })}
              onClick={async () => {
                await commands.notchDone(item);
                setItems(await commands.notchItems());
              }}
            >
              <Square size={15} aria-hidden="true" />
              <span>{item}</span>
            </button>
          ))}
        </section>
      )}
      <button
        type="button"
        className="no-hide"
        onClick={() => commands.notchHide()}
      >
        {t("overlay.bar.hideForHour")}
      </button>
    </div>
  );
};
