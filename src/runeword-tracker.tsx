import React from "react";
import ReactDOM from "react-dom/client";
import { I18nRuntime } from "./i18n";
import { RunewordTrackerWindow } from "./pages/RunewordTrackerWindow";
import "./styles/globals.css";
import "./styles/workspace.css";
import { syncMotionPreference } from "./store/motionPreference";

syncMotionPreference();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <I18nRuntime />
    <RunewordTrackerWindow />
  </React.StrictMode>
);
