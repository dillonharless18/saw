import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CatchPageFailure } from "./PageFailed";

afterEach(cleanup);
beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  return () => vi.restoreAllMocks();
});

function FailsToDraw(): never {
  throw new Error("Cannot read the track list");
}

const reloadButton = () => screen.queryByRole("button", { name: "Reload" });

describe("a page that fails while drawing", () => {
  it("shows what went wrong and a Reload instead of an empty window", () => {
    render(
      <CatchPageFailure onReload={() => {}}>
        <FailsToDraw />
      </CatchPageFailure>,
    );

    expect(screen.getByRole("alertdialog", { name: "SAW's window stopped" })).not.toBeNull();
    expect(screen.getByText("Cannot read the track list")).not.toBeNull();
    expect(reloadButton()).not.toBeNull();
  });

  it("says Reload keeps the music but may lose the conversation since it was last saved", () => {
    render(
      <CatchPageFailure onReload={() => {}}>
        <FailsToDraw />
      </CatchPageFailure>,
    );

    expect(
      screen.getByText(
        "Reload to carry on. The music stays open in SAW, but the conversation since it was last saved may be lost.",
      ),
    ).not.toBeNull();
  });

  it("reloads the page when Reload is pressed", async () => {
    const reload = vi.fn();
    render(
      <CatchPageFailure onReload={reload}>
        <FailsToDraw />
      </CatchPageFailure>,
    );

    await userEvent.setup().click(reloadButton()!);

    expect(reload).toHaveBeenCalledTimes(1);
  });

  it("shows something thrown that is not an Error as its text", () => {
    function ThrowsAString(): never {
      throw "the engine is not answering";
    }
    render(
      <CatchPageFailure onReload={() => {}}>
        <ThrowsAString />
      </CatchPageFailure>,
    );

    expect(screen.getByText("the engine is not answering")).not.toBeNull();
  });
});

describe("a page that draws", () => {
  it("is shown as itself, with no Reload", () => {
    render(
      <CatchPageFailure onReload={() => {}}>
        <p>The tracks</p>
      </CatchPageFailure>,
    );

    expect(screen.getByText("The tracks")).not.toBeNull();
    expect(reloadButton()).toBeNull();
  });
});
