import React from "react";
import ReactDOM from "react-dom/client";

import "./theme.css";
import App from "./App";
import { tauriBridge } from "./bridge";
import { CatchPageFailure } from "./PageFailed";

const rootElement = document.getElementById("root") as HTMLElement;
const page = (
  <CatchPageFailure onReload={() => window.location.reload()}>
    <App bridge={tauriBridge} />
  </CatchPageFailure>
);

ReactDOM.createRoot(rootElement).render(<React.StrictMode>{page}</React.StrictMode>);
