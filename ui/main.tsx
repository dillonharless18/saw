import React from "react";
import ReactDOM from "react-dom/client";

import "./theme.css";
import App from "./App";
import { tauriBridge } from "./bridge";

const rootElement = document.getElementById("root") as HTMLElement;
const page = <App bridge={tauriBridge} />;

ReactDOM.createRoot(rootElement).render(<React.StrictMode>{page}</React.StrictMode>);
