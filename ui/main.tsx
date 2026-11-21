import React from "react";
import ReactDOM from "react-dom/client";

import "./theme.css";
import App from "./App";
import { tauriTransport } from "./transport";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App transport={tauriTransport} />
  </React.StrictMode>,
);
