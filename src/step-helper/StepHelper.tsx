import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import {
  commands,
  type AreaShare,
  type Step,
  type StepHelperEnd,
  type StepHelperView,
} from "@/bindings";
import { placeInWindow, type Box } from "../screen-ask/place";
import { Bars, Frame, screenSize, share } from "../screen-ask/ScreenAsk";
import "./StepHelper.css";

const box = (area: AreaShare): Box => ({
  x: area.x * innerWidth,
  y: area.y * innerHeight,
  width: area.width * innerWidth,
  height: area.height * innerHeight,
});

/** Nothing fitted, so the card names what is there. */
const NOTHING_FITTED: StepHelperEnd[] = [
  "nothing-found",
  "needs-model",
  "no-answer",
];
/** Saying more would end the same way. */
const NO_MORE: StepHelperEnd[] = [
  "off-limits",
  "nothing-to-use",
  "no-microphone",
];

/** The step-by-step helper's card at the bottom of the window it works in, and
 *  a frame around the control in use. It never has the keyboard: Escape
 *  reaches the app as a shortcut. */
export const StepHelper: React.FC = () => {
  const { t } = useTranslation();
  const [view, setView] = useState<StepHelperView | null>(null);
  const [at, setAt] = useState<Box | null>(null);
  const card = useRef<HTMLDivElement>(null);

  useEffect(() => {
    // Views can come back in another order than they were asked for.
    let asked = 0;
    const refresh = async () => {
      const mine = ++asked;
      const next = await commands.stepHelperView();
      if (mine === asked) setView(next);
    };
    refresh();
    const unlisten = listen("step-helper-changed", refresh);
    return () => {
      asked = Infinity;
      unlisten.then((stop) => stop());
    };
  }, []);

  // The card is placed by its real size, and the app then lets clicks through
  // everywhere else.
  useLayoutEffect(() => {
    const shown = card.current;
    if (!view || !shown) return;
    const update = () => {
      const { offsetWidth: width, offsetHeight: height } = shown;
      const next = placeInWindow(
        view.place && box(view.place),
        view.frame && box(view.frame),
        { width, height },
        screenSize(),
      );
      setAt(next);
      commands.stepHelperCard(share(next));
    };
    update();
    const sizes = new ResizeObserver(update);
    sizes.observe(shown);
    return () => sizes.disconnect();
  }, [view]);

  if (!view) return null;
  const { stage, steps, request } = view;

  const stop = (label: string, primary = true) => (
    <button
      type="button"
      className={`sa-button ${primary ? "primary" : ""}`}
      onClick={() => commands.stepHelperClose()}
    >
      {label}
    </button>
  );
  const did = (step: Step) => {
    const text = t(`stepHelper.did.${step.kind}`, { ...step });
    return step.asked ? t("stepHelper.afterYes", { step: text }) : text;
  };

  return (
    <div className="sa-screen on-band">
      {view.frame && <Frame box={box(view.frame)} />}
      <div
        ref={card}
        className={`sa-card sh-card ${stage.stage === "listening" ? "small" : ""}`}
        style={
          at
            ? { left: at.x, top: at.y }
            : { left: 0, top: 0, visibility: "hidden" }
        }
      >
        {stage.stage === "listening" && (
          <p className="sa-line" role="status">
            <Bars />
            {t("stepHelper.listening")}
          </p>
        )}
        {stage.stage === "thinking" && (
          <>
            {request && <p className="sh-label">{request}</p>}
            <p className="sa-line" role="status">
              <span className="sa-lamp" aria-hidden="true" />
              {t("stepHelper.thinking")}
            </p>
            <div className="sa-buttons">{stop(t("stepHelper.stopKey"))}</div>
          </>
        )}
        {stage.stage === "doing" && (
          <>
            <p className="sh-label">
              {t("stepHelper.count", { count: steps.length + 1 })}
            </p>
            <p className="sh-text" role="status">
              {t(`stepHelper.doing.${stage.step.kind}`, { ...stage.step })}
            </p>
            <div className="sa-buttons">{stop(t("stepHelper.stopKey"))}</div>
          </>
        )}
        {stage.stage === "asking" && (
          <>
            <p className="sh-text" role="alert">
              {t(
                stage.step.name
                  ? `stepHelper.ask.${stage.step.kind}`
                  : "stepHelper.ask.unnamed",
                { ...stage.step },
              )}
            </p>
            {stage.step.over && (
              <p className="sh-note">
                {t("stepHelper.over", { text: stage.step.over })}
              </p>
            )}
            <div className="sa-buttons">
              {stop(t("stepHelper.stop"), false)}
              <button
                type="button"
                className="sa-button primary"
                onClick={() => commands.stepHelperAnswer(true)}
              >
                {t(`stepHelper.yes.${stage.step.kind}`, { ...stage.step })}
              </button>
            </div>
          </>
        )}
        {stage.stage === "finished" && (
          <>
            <p className="sh-text" role="status">
              {t(`stepHelper.end.${stage.end}`)}
            </p>
            {steps.length > 0 && (
              <ul className="sh-steps">
                {steps.map((step, i) => (
                  <li key={i}>{did(step)}</li>
                ))}
              </ul>
            )}
            {NOTHING_FITTED.includes(stage.end) && view.names.length > 0 && (
              <p className="sh-note">
                {t("stepHelper.names", { names: view.names.join(", ") })}
              </p>
            )}
            <div className="sa-buttons">
              {view.can_put_back && (
                <button
                  type="button"
                  className="sa-button"
                  onClick={() => commands.stepHelperPutBack()}
                >
                  {t("stepHelper.putBack")}
                </button>
              )}
              {!NO_MORE.includes(stage.end) && (
                <button
                  type="button"
                  className="sa-button"
                  onClick={() => commands.stepHelperMore()}
                >
                  {t("stepHelper.more")}
                </button>
              )}
              {stop(t("stepHelper.close"))}
            </div>
          </>
        )}
      </div>
    </div>
  );
};
