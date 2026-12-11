import { act } from "@testing-library/react";
import { createRoot } from "react-dom/client";

export async function letTheAppRunItsEffects() {
  const elsewhere = createRoot(document.createElement("div"));
  await act(async () => elsewhere.render(null));
  act(() => elsewhere.unmount());
}
