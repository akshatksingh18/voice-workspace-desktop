import React from "react";
import ReactDOM from "react-dom/client";
import { Notch } from "./Notch";
import "@/i18n";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Notch />
  </React.StrictMode>,
);
