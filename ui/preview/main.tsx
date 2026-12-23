import ReactDOM from "react-dom/client";

import "../theme.css";
import { mountSaw } from "../mountSaw";
import { putColoursOnPage } from "../themes/coloursOnPage";
import { openScene } from "./openScene";
import { previewProps } from "./previewProps";
import { SceneList } from "./SceneList";
import { sceneNamed } from "./scenes";

const rootElement = document.getElementById("root") as HTMLElement;
const asked = new URLSearchParams(window.location.search).get("scene");
const scene = sceneNamed(asked);

if (scene === null) {
  ReactDOM.createRoot(rootElement).render(<SceneList asked={asked} />);
} else {
  const props = previewProps(scene);
  putColoursOnPage(document, scene.colours);
  mountSaw(rootElement, props);
  void openScene(scene, props.bridge).then(() => {
    document.body.dataset.scene = "ready";
  });
}
