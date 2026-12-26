import React from "react";
import ReactDOM from "react-dom/client";
import { StepHelper } from "./StepHelper";
import "@/i18n";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <StepHelper />
  </React.StrictMode>,
);
