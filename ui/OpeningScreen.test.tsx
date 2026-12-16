import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { OpeningScreen } from "./OpeningScreen";

afterEach(cleanup);

describe("the loading screen", () => {
  it("shows the project's name, a bar of plugins started out of all, and the words", () => {
    render(<OpeningScreen screen={{ kind: "loading", name: "dembow", words: "Opening “dembow”… starting plugins, 3 of 10.", progress: { started: 3, of: 10 } }} />);

    expect(screen.getByRole("heading", { name: "dembow" })).toBeTruthy();
    const bar = screen.getByRole("progressbar", { name: "Plugins started" });
    expect([bar.getAttribute("value"), bar.getAttribute("max")]).toEqual(["3", "10"]);
    expect(screen.getByRole("status").textContent).toBe("Opening “dembow”… starting plugins, 3 of 10.");
  });

  it("shows a spinner with no amount when the project has no plugins", () => {
    render(<OpeningScreen screen={{ kind: "loading", name: "dembow", words: "Opening “dembow”…", progress: null }} />);

    const spinner = screen.getByRole("progressbar", { name: "Opening" });
    expect(spinner.hasAttribute("aria-valuenow")).toBe(false);
    expect(spinner.tagName).not.toBe("PROGRESS");
  });

  it("covers the window with nothing on it before the core says what opens", () => {
    const { container } = render(<OpeningScreen screen={{ kind: "blank" }} />);

    expect(container.querySelector(".opening-screen")?.textContent).toBe("");
    expect(screen.getByRole("status").textContent).toBe("");
  });

  it("is not there while the project shows", () => {
    const { container } = render(<OpeningScreen screen={{ kind: "project" }} />);

    expect(container.innerHTML).toBe("");
  });
});
