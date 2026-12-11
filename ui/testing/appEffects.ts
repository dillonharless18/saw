import { act } from "@testing-library/react";
import { createRoot } from "react-dom/client";

export async function letTheAppRunItsEffects() {
  const throwawayRoot = createRoot(document.createElement("div"));
  await act(async () => throwawayRoot.render(null));
  act(() => throwawayRoot.unmount());
}
