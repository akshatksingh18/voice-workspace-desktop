import React from "react";
import ReactDOM from "react-dom/client";
import { ScreenAsk } from "./ScreenAsk";
import "@/i18n";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ScreenAsk />
  </React.StrictMode>,
);
