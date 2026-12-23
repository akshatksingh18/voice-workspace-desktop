import React from "react";
import { HistorySettings } from "../settings/history/HistorySettings";
import { Console } from "./Console";

/** The first page: everything dictated, with the instrument panel beside it. */
export const DictationPage: React.FC = () => (
  <div className="mx-auto flex w-full max-w-[1180px] flex-col gap-6 min-[800px]:flex-row-reverse min-[800px]:items-start">
    <Console className="min-[800px]:sticky min-[800px]:top-6 min-[800px]:w-[270px] min-[800px]:shrink-0" />
    <div className="min-w-0 flex-1">
      <HistorySettings />
    </div>
  </div>
);
