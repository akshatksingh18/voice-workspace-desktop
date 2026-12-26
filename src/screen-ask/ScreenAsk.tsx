import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { commands, type AreaShare, type ScreenAskView } from "@/bindings";
import { boxBetween, placeCard, type Box } from "./place";
import "./ScreenAsk.css";

/** Smaller than this was a click, not a box. */
const SMALLEST = 16;
/** How far each bar follows the voice. */
const BARS = [0.45, 0.8, 1, 0.7, 0.4];

export const screenSize = () => ({ width: innerWidth, height: innerHeight });

/** The same place as shares of the window, which the display's scale and the
 *  text size do not change. */
export const share = (box: Box): AreaShare => ({
  x: box.x / innerWidth,
  y: box.y / innerHeight,
  width: box.width / innerWidth,
  height: box.height / innerHeight,
});

export const Bars: React.FC = () => {
  const [level, setLevel] = useState(0);
  useEffect(() => {
    const unlisten = listen<number>("screen-ask-level", ({ payload }) =>
      setLevel(payload),
    );
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);
  return (
    <span className="sa-bars" aria-hidden="true">
      {BARS.map((part, i) => (
        <i key={i} style={{ height: 4 + 14 * part * level }} />
      ))}
    </span>
  );
};

/** Draw a box, ask by voice, read the answer beside the box. The window never
 *  has the keyboard: Escape reaches the app as a shortcut. */
export const ScreenAsk: React.FC = () => {
  const { t } = useTranslation();
  const [view, setView] = useState<ScreenAskView | null>(null);
  const [from, setFrom] = useState<{ x: number; y: number } | null>(null);
  const [box, setBox] = useState<Box | null>(null);
  const [copied, setCopied] = useState(false);
  const [place, setPlace] = useState<Box | null>(null);
  const card = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const refresh = async () => {
      const next = await commands.screenAskView();
      setView(next);
      setCopied(false);
      if (next?.step === "mark") {
        setFrom(null);
        setBox(null);
        setPlace(null);
      }
    };
    refresh();
    const unlisten = listen("screen-ask-changed", refresh);
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  const asking = view !== null && view.step !== "mark";
  const small = view?.step === "listening" || view?.step === "thinking";

  // The card is placed by its real size, and the app then lets clicks through
  // everywhere else.
  useLayoutEffect(() => {
    const shown = card.current;
    if (!asking || !box || !shown) return;
    const update = () => {
      const { offsetWidth: width, offsetHeight: height } = shown;
      const next = placeCard(box, { width, height }, screenSize(), small);
      setPlace(next);
      commands.screenAskCard(share(next));
    };
    update();
    const sizes = new ResizeObserver(update);
    sizes.observe(shown);
    return () => sizes.disconnect();
  }, [asking, box, small]);

  if (!view) return null;

  const draw = (event: React.PointerEvent) => {
    if (from) {
      setBox(boxBetween(from, { x: event.clientX, y: event.clientY }));
    }
  };

  if (!asking) {
    return (
      <div
        className={`sa-screen on-band ${box ? "" : "dim"}`}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          setFrom({ x: event.clientX, y: event.clientY });
        }}
        onPointerMove={draw}
        onPointerUp={(event) => {
          if (!from) return;
          const done = boxBetween(from, { x: event.clientX, y: event.clientY });
          setFrom(null);
          if (done.width < SMALLEST || done.height < SMALLEST) {
            setBox(null);
            return;
          }
          setBox(done);
          commands.screenAskBox(share(done));
        }}
        onPointerCancel={() => {
          setFrom(null);
          setBox(null);
        }}
      >
        {box && <Frame box={box} cutout />}
        {!from && !box && (
          <p className="sa-hint" role="status">
            {t("screenAsk.mark")}
          </p>
        )}
      </div>
    );
  }

  const close = (
    <button
      type="button"
      className="sa-button primary"
      onClick={() => commands.screenAskClose()}
    >
      {t("screenAsk.close")}
    </button>
  );
  const again = (
    <button
      type="button"
      className="sa-button"
      onClick={() => commands.screenAskAgain()}
    >
      {t(view.step === "answer" ? "screenAsk.again" : "screenAsk.retry")}
    </button>
  );

  return (
    <div className="sa-screen on-band">
      {box && <Frame box={box} />}
      <div
        ref={card}
        className={`sa-card ${small ? "small" : ""}`}
        style={
          place
            ? { left: place.x, top: place.y }
            : { left: 0, top: 0, visibility: "hidden" }
        }
      >
        {view.step === "listening" && (
          <p className="sa-line" role="status">
            <Bars />
            {t("screenAsk.listening")}
          </p>
        )}
        {view.step === "thinking" && (
          <p className="sa-line" role="status">
            <span className="sa-lamp" aria-hidden="true" />
            <span className="sa-said">
              {view.question || t("screenAsk.thinking")}
            </span>
          </p>
        )}
        {view.step === "answer" && (
          <>
            <p className="sa-question">{view.question}</p>
            <p className="sa-answer" role="status">
              {view.answer}
            </p>
            <div className="sa-buttons">
              <button
                type="button"
                className="sa-button"
                onClick={async () => {
                  const result = await commands.screenAskCopy();
                  setCopied(result.status === "ok");
                }}
              >
                {t(copied ? "screenAsk.copied" : "screenAsk.copy")}
              </button>
              {again}
              {close}
            </div>
          </>
        )}
        {view.step === "problem" && (
          <>
            <p className="sa-answer" role="alert">
              {t(`screenAsk.problem.${view.problem}`)}
            </p>
            <div className="sa-buttons">
              {again}
              {close}
            </div>
          </>
        )}
      </div>
    </div>
  );
};

export const Frame: React.FC<{ box: Box; cutout?: boolean }> = ({
  box,
  cutout,
}) => (
  <div
    className={`sa-frame ${cutout ? "cutout" : ""}`}
    style={{ left: box.x, top: box.y, width: box.width, height: box.height }}
  />
);
