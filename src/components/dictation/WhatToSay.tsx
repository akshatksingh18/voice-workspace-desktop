import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "../../hooks/useOsType";
import { useSettings } from "../../hooks/useSettings";

const PUNCTUATION = ["marks", "lines"];
const FIXES = ["sorry", "scratch"];
const LAST = ["lastWords", "swap", "not", "reshape", "list"];

const LIST =
  "mt-2.5 grid grid-cols-2 gap-x-6 gap-y-3 text-[13px] leading-snug max-[700px]:grid-cols-1";

/** Phrases the app acts on; only those its settings leave on. */
export const WhatToSay: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  const corrections = getSetting("spoken_corrections_enabled") ?? true;
  const last =
    osType === "windows" &&
    corrections &&
    (getSetting("correct_last_enabled") ?? true);

  const row = (id: string) => (
    <li key={id}>
      <p>{t(`console.say.phrases.${id}.say`)}</p>
      <p className="text-ink-2">{t(`console.say.phrases.${id}.does`)}</p>
    </li>
  );

  return (
    <details className="border-t border-line px-6 py-3">
      <summary className="cursor-pointer text-[13px] text-ink-2 hover:text-text">
        {t("console.say.title")}
      </summary>
      <ul className={LIST}>
        {PUNCTUATION.map(row)}
        {getSetting("technical_formatting_enabled") && row("emoji")}
        {corrections && FIXES.map(row)}
        {getSetting("spoken_send_enabled") && row("send")}
      </ul>
      {last && (
        <>
          <p className="mt-4 text-[13px] text-ink-2">{t("console.say.last")}</p>
          <ul className={LIST}>{LAST.map(row)}</ul>
        </>
      )}
    </details>
  );
};
