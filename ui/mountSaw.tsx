import React from "react";
import ReactDOM from "react-dom/client";

import App, { type AppProps } from "./App";
import { CatchPageFailure } from "./PageFailed";

export function mountSaw(rootElement: HTMLElement, props: AppProps) {
  const page = (
    <CatchPageFailure onReload={() => window.location.reload()}>
      <App {...props} />
    </CatchPageFailure>
  );
  ReactDOM.createRoot(rootElement).render(<React.StrictMode>{page}</React.StrictMode>);
}
