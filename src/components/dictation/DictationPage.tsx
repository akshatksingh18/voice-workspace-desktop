import React from "react";
import { HistorySettings } from "../settings/history/HistorySettings";
import { Console } from "./Console";
import { Greeting } from "./Greeting";

/** The first page: what the app is ready for, then everything dictated. */
export const DictationPage: React.FC = () => (
  <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
    <Greeting />
    <Console />
    <HistorySettings />
  </div>
);
