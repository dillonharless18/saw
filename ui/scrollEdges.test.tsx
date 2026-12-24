import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { edgesHidden, NOTHING_HIDDEN } from "./edgesHidden";
import { ScrollEdges } from "./ScrollEdges";

afterEach(cleanup);

describe("which edges of a scrolling box hide something", () => {
  it("hides nothing when everything fits", () => {
    expect(edgesHidden({ start: 0, size: 400, whole: 400 })).toEqual(NOTHING_HIDDEN);
  });

  it("hides more after when the box is at its start and the whole is longer", () => {
    expect(edgesHidden({ start: 0, size: 400, whole: 1000 })).toEqual({ before: false, after: true });
  });

  it("hides more before when scrolled to the end", () => {
    expect(edgesHidden({ start: 600, size: 400, whole: 1000 })).toEqual({ before: true, after: false });
  });

  it("hides both when scrolled part way", () => {
    expect(edgesHidden({ start: 300, size: 400, whole: 1000 })).toEqual({ before: true, after: true });
  });

  it("does not count a part pixel left over by a fractional size", () => {
    expect(edgesHidden({ start: 0.5, size: 400, whole: 401 })).toEqual(NOTHING_HIDDEN);
  });
});

function sized(element: HTMLElement, { size, whole }: { size: number; whole: number }) {
  Object.defineProperty(element, "clientWidth", { configurable: true, value: size });
  Object.defineProperty(element, "scrollWidth", { configurable: true, value: whole });
}

describe("a scrolling box that shows there is more", () => {
  it("marks the edge that hides something, and follows a scroll", () => {
    const { rerender } = render(
      <ScrollEdges axis="x" className="strips" label="Strips">
        <span>a strip</span>
      </ScrollEdges>,
    );
    const view = screen.getByRole("group", { name: "Strips" });
    sized(view, { size: 400, whole: 1000 });
    rerender(
      <ScrollEdges axis="x" className="strips" label="Strips">
        <span>a strip</span>
      </ScrollEdges>,
    );
    const frame = view.parentElement!;
    expect(frame.classList.contains("is-more-after")).toBe(true);
    expect(frame.classList.contains("is-more-before")).toBe(false);

    view.scrollLeft = 600;
    fireEvent.scroll(view);

    expect(frame.classList.contains("is-more-before")).toBe(true);
    expect(frame.classList.contains("is-more-after")).toBe(false);
  });

  it("marks nothing when everything fits", () => {
    render(
      <ScrollEdges axis="y" className="rows" label="Rows">
        <span>a row</span>
      </ScrollEdges>,
    );
    const frame = screen.getByRole("group", { name: "Rows" }).parentElement!;
    expect(frame.classList.contains("is-more-after")).toBe(false);
    expect(frame.classList.contains("is-more-before")).toBe(false);
  });
});
