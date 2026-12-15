import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { quoteInSelection } from "./quoteSelection";

const PLACE = new DOMRect(10, 20, 30, 16);

beforeEach(() => {
  Range.prototype.getBoundingClientRect = () => PLACE;
});
afterEach(() => {
  document.body.replaceChildren();
});

function chatOf(html: string) {
  const list = document.createElement("div");
  list.innerHTML = html;
  document.body.append(list);
  return list;
}

const textIn = (list: HTMLElement, selector: string) => list.querySelector(selector)!.firstChild!;

function selected(from: Node, start: number, to: Node, end: number) {
  const selection = document.getSelection()!;
  selection.setBaseAndExtent(from, start, to, end);
  return selection;
}

describe("the quote in a selection", () => {
  it("is the selected text of one of Claude's replies, with that reply's text, placed below the selection", () => {
    const list = chatOf(`<div id="a" data-quotable="Two notes, a fifth apart.">Two notes, a fifth apart.</div>`);
    const text = textIn(list, "#a");

    expect(quoteInSelection(selected(text, 10, text, 24), list)).toEqual({
      quote: { text: "a fifth apart", reply: "Two notes, a fifth apart." },
      at: { top: PLACE.bottom + 4, left: PLACE.left },
    });
  });

  it("is none when the selection runs from one reply into another", () => {
    const list = chatOf(`<div id="a" data-quotable="First.">First.</div><div id="b" data-quotable="Second.">Second.</div>`);

    expect(quoteInSelection(selected(textIn(list, "#a"), 0, textIn(list, "#b"), 3), list)).toBeNull();
  });

  it("is none in a message that is not a reply of Claude's to quote, such as the user's own or the reply still being written", () => {
    const list = chatOf(`<div id="user">my question</div><div id="live" class="live-reply">Writing so far</div>`);

    expect(quoteInSelection(selected(textIn(list, "#user"), 0, textIn(list, "#user"), 2), list)).toBeNull();
    expect(quoteInSelection(selected(textIn(list, "#live"), 0, textIn(list, "#live"), 7), list)).toBeNull();
  });

  it("is none for nothing selected, only spaces, or a reply outside the chat's list", () => {
    const list = chatOf(`<div id="a" data-quotable="Two  notes">Two  notes</div>`);
    const elsewhere = chatOf(`<div id="b" data-quotable="Elsewhere">Elsewhere</div>`);
    const text = textIn(list, "#a");

    expect(quoteInSelection(selected(text, 1, text, 1), list)).toBeNull();
    expect(quoteInSelection(selected(text, 3, text, 5), list)).toBeNull();
    expect(quoteInSelection(selected(textIn(elsewhere, "#b"), 0, textIn(elsewhere, "#b"), 4), list)).toBeNull();
    expect(quoteInSelection(null, list)).toBeNull();
  });
});
