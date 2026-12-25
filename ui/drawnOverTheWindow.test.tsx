import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { StrictMode, useState } from "react";
import { afterEach, describe, expect, it } from "vitest";

import { DeepDialogsUp, useDeepDialogCount, useDrawnOverTheWindow } from "./drawnOverTheWindow";
import { pageFilesHaving } from "./testing/pageSources";

afterEach(cleanup);

function Dialog({ name, onClose }: { name: string; onClose(): void }) {
  const { close, drawOverTheWindow } = useDrawnOverTheWindow(onClose);
  return drawOverTheWindow(
    <div role="dialog" aria-label={name}>
      <button type="button" onClick={close}>
        {`Close ${name}`}
      </button>
    </div>,
  );
}

function Window({ names }: { names: readonly string[] }) {
  const { deepDialogUp, count } = useDeepDialogCount();
  const [up, setUp] = useState(names);
  return (
    <DeepDialogsUp value={count}>
      <output aria-label="Counted">{deepDialogUp ? "a dialog is up" : "none up"}</output>
      {up.map((name) => (
        <Dialog key={name} name={name} onClose={() => setUp((now) => now.filter((other) => other !== name))} />
      ))}
      <button type="button" onClick={() => setUp([])}>
        Draw the page anew
      </button>
      <button type="button" onClick={() => setUp((now) => [...now, "Lens"])}>
        Open another
      </button>
    </DeepDialogsUp>
  );
}

const counted = () => screen.getByRole("status", { name: "Counted" }).textContent;

describe("a dialog drawn over the window", () => {
  it("is drawn into the page's body, outside the part that goes inert", () => {
    const { container } = render(<Window names={["Fades"]} />);
    expect(container.contains(screen.getByRole("dialog", { name: "Fades" }))).toBe(false);
  });

  it("is counted while it is up", () => {
    render(<Window names={["Fades"]} />);
    expect(counted()).toBe("a dialog is up");
  });

  it("leaves nothing counted once its close has run and it is gone, so the next one counts", () => {
    render(<Window names={["Fades"]} />);
    fireEvent.click(screen.getByRole("button", { name: "Close Fades" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(counted()).toBe("none up");
    fireEvent.click(screen.getByRole("button", { name: "Open another" }));
    expect(counted()).toBe("a dialog is up");
  });

  it("is let go when it goes without its close", () => {
    render(<Window names={["Fades"]} />);
    fireEvent.click(screen.getByRole("button", { name: "Draw the page anew" }));
    expect(counted()).toBe("none up");
    fireEvent.click(screen.getByRole("button", { name: "Open another" }));
    expect(counted()).toBe("a dialog is up");
  });

  it("leaves the other counted when one of two closes", () => {
    render(<Window names={["Fades", "Picture"]} />);
    fireEvent.click(screen.getByRole("button", { name: "Close Fades" }));
    expect(counted()).toBe("a dialog is up");
    fireEvent.click(screen.getByRole("button", { name: "Close Picture" }));
    expect(counted()).toBe("none up");
  });

  it("is counted once when React mounts it twice in strict mode", () => {
    render(
      <StrictMode>
        <Window names={["Fades"]} />
      </StrictMode>,
    );
    expect(counted()).toBe("a dialog is up");
    fireEvent.click(screen.getByRole("button", { name: "Close Fades" }));
    expect(counted()).toBe("none up");
    fireEvent.click(screen.getByRole("button", { name: "Open another" }));
    expect(counted()).toBe("a dialog is up");
  });
});

describe("drawing over the window", () => {
  it("happens only through the hook that counts the dialog", () => {
    expect(pageFilesHaving(/createPortal/)).toEqual(["./drawnOverTheWindow.tsx"]);
  });
});
