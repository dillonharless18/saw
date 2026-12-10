import "./theme.css";
import { tauriBridge } from "./bridge";
import { mountSaw } from "./mountSaw";

mountSaw(document.getElementById("root") as HTMLElement, { bridge: tauriBridge });
