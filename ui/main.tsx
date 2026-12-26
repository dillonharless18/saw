import "./theme.css";
import { tauriBridge } from "./bridge";
import { mountSaw } from "./mountSaw";

const rootElement = document.getElementById("root") as HTMLElement;

if (import.meta.env.MODE === "check") {
  void import("./check/mountCheck").then(({ mountCheck }) => mountCheck(rootElement));
} else {
  mountSaw(rootElement, { bridge: tauriBridge });
}
