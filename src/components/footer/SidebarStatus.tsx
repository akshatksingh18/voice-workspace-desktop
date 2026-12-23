import React from "react";

import ModelSelector from "../model-selector";
import TranscriptionStatus from "./TranscriptionStatus";

/** The sidebar's foot: files being transcribed, and the model in use. */
const SidebarStatus: React.FC<{ onShowHistory: () => void }> = ({
  onShowHistory,
}) => (
  <div className="flex flex-col gap-1 px-2.5 text-[12px] text-ink-2 max-[759px]:hidden">
    <TranscriptionStatus onShowHistory={onShowHistory} />
    <ModelSelector />
  </div>
);

export default SidebarStatus;
