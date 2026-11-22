import React from "react";
import ReactDOM from "react-dom/client";

import { App } from "./App";
import "./design-system.css";
import "./cockpit.css";
import "./reactor-bay.css";
import "./command-reference.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
