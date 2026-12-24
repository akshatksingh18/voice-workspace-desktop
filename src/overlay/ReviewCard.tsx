import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";

/**
 * A finished dictation, to read and change before it is pasted. Enter (or
 * Insert) pastes what stands here, Escape leaves it in History only.
 */
export const ReviewCard: React.FC<{ text: string }> = ({ text }) => {
  const { t } = useTranslation();
  const [draft, setDraft] = useState(text);
  const box = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    // The window gets the keyboard a moment after it shows.
    const focus = () => box.current?.focus();
    focus();
    box.current?.setSelectionRange(text.length, text.length);
    window.addEventListener("focus", focus);
    return () => window.removeEventListener("focus", focus);
  }, [text]);

  const insert = () => void commands.answerReview(draft);
  const leave = () => void commands.answerReview(null);

  return (
    <div
      className="scard eedit"
      role="dialog"
      aria-label={t("overlay.review.title")}
    >
      <textarea
        ref={box}
        className="etext"
        aria-label={t("overlay.review.text")}
        value={draft}
        onChange={(event) => {
          setDraft(event.target.value);
          void commands.keepReviewDraft(event.target.value);
        }}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            insert();
          } else if (event.key === "Escape") {
            event.preventDefault();
            leave();
          }
        }}
      />
      <div className="ekeys">
        <span className="ehint">{t("overlay.review.newLine")}</span>
        <button className="ekey" onClick={leave}>
          <kbd>{t("overlay.voiceEdit.keepKey")}</kbd>{" "}
          {t("overlay.review.leave")}
        </button>
        <button className="ekey primary" onClick={insert}>
          <kbd>{t("overlay.voiceEdit.replaceKey")}</kbd>{" "}
          {t("overlay.voiceEdit.insert")}
        </button>
      </div>
    </div>
  );
};
