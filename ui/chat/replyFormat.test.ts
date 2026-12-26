import { describe, expect, it } from "vitest";

import { SONG_REVIEW } from "../testing/songReview";
import { plainText } from "../testing/replyText";
import { type Block, type Inline, formatted } from "./replyFormat";

const words = (text: string) => [{ text }];
const letters = (text: string) => text.replace(/[^\p{L}\p{N}]/gu, "");

describe("reading the formatting in Claude's replies", () => {
  it("reads a song review as a bold line, a bulleted list and a numbered list with bold openings", () => {
    expect(formatted(SONG_REVIEW)).toEqual<Block[]>([
      { paragraph: words("It sits in the reggaeton range.") },
      {
        list: {
          ordered: false,
          items: [
            { number: null, words: words("The kick lands on every beat."), children: [] },
            { number: null, words: words("The snares sit 3+3+2 sixteenths after beats 1 and 3, so the dembow is correct."), children: [] },
            { number: null, words: words('The bass anticipates on the "and" of 2 and the "and" of 4. That is the right push for this style.'), children: [] },
          ],
        },
      },
      { paragraph: [{ bold: words("What I'd change") }] },
      {
        list: {
          ordered: true,
          items: [
            { number: 1, words: [{ bold: words("The dembow barely varies.") }, { text: " The pattern is nearly identical for long stretches." }], children: [] },
            { number: 2, words: [{ bold: words("The bass never rests.") }, { text: " A gap before bar 5 would let the chorus land." }], children: [] },
          ],
        },
      },
    ]);
  });

  it("shows no asterisks from a song review", () => {
    expect(plainText(formatted(SONG_REVIEW))).not.toContain("*");
  });

  it.each(["C#", "5 * 3", "bar_3", "ii–V–I", "#1", "Bar 4 ends on V. 1. Then it resolves.", "C# minor, bar_3 to bar_4, 5 * 3 = 15", "2*3*4", "a_b_c", "1.5 bars", "-3 dB", "---", "> a quote", "<b>bold</b> & <script>alert(1)</script>"])(
    "leaves %j as it is",
    (text) => {
      expect(formatted(text)).toEqual([{ paragraph: words(text) }]);
    },
  );

  it("draws a heading as a bold line of its words, without closing hashes", () => {
    expect(formatted("## The chorus")).toEqual([{ heading: words("The chorus") }]);
    expect(formatted("## The chorus ##")).toEqual([{ heading: words("The chorus") }]);
    expect(formatted("# ##")).toEqual([{ heading: words("##") }]);
  });

  it("reads a line starting with a number and a dot as a numbered item that shows the same number", () => {
    expect(formatted("1. Then it resolves.")).toEqual([{ list: { ordered: true, items: [{ number: 1, words: words("Then it resolves."), children: [] }] } }]);
  });

  it.each(["* * *", "- - -"])("leaves the rule %j as it is", (text) => {
    expect(formatted(text)).toEqual([{ paragraph: words(text) }]);
  });

  it("keeps a row's extra cells in its last cell, and reads a header of no cells as text", () => {
    expect(formatted("| a | b |\n|---|---|\n| 1 | 2 | 3 |")).toEqual([{ table: { header: [words("a"), words("b")], rows: [[words("1"), words("2 | 3")]] } }]);
    expect(plainText(formatted("|\n|\n| a | b |"))).toContain("a");
  });

  it("reads italics and code, and leaves an unclosed mark as it is", () => {
    expect(formatted("A *softer* hit on `bar_3`, and **not this")).toEqual([
      { paragraph: [{ text: "A " }, { italic: words("softer") }, { text: " hit on " }, { code: "bar_3" }, { text: ", and **not this" }] },
    ]);
  });

  it("keeps a mark written after a backslash", () => {
    expect(formatted("5 \\* 3 and \\*not italic\\*")).toEqual([{ paragraph: words("5 * 3 and *not italic*") }]);
  });

  it("shows a link's words and address as text", () => {
    expect(formatted("See [the manual](https://example.com/manual) for more.")).toEqual([{ paragraph: words("See the manual (https://example.com/manual) for more.") }]);
  });

  it("reads a code block to its closing fence, marks and all", () => {
    expect(formatted("Try:\n```text\n1.1.000 C4 **1/4**\n# not a heading\n```\nDone.")).toEqual([
      { paragraph: words("Try:") },
      { code: "1.1.000 C4 **1/4**\n# not a heading" },
      { paragraph: words("Done.") },
    ]);
  });

  it("nests one level of list under an item", () => {
    expect(formatted("1. Verse\n   - drums\n   - bass\n2. Chorus")).toEqual([
      {
        list: {
          ordered: true,
          items: [
            { number: 1, words: words("Verse"), children: [{ ordered: false, items: [{ number: null, words: words("drums"), children: [] }, { number: null, words: words("bass"), children: [] }] }] },
            { number: 2, words: words("Chorus"), children: [] },
          ],
        },
      },
    ]);
  });

  it("keeps a list going across a blank line, and a lazy line in its item", () => {
    expect(formatted("- a\nstill a\n\n- b\n\n  more of b\n\nAfter")).toEqual([
      {
        list: {
          ordered: false,
          items: [
            { number: null, words: words("a\nstill a"), children: [] },
            { number: null, words: words("b\n\nmore of b"), children: [] },
          ],
        },
      },
      { paragraph: words("After") },
    ]);
  });

  it("keeps the numbers as Claude wrote them", () => {
    expect(formatted("3. Third\n7. Seventh")).toEqual([
      {
        list: {
          ordered: true,
          items: [
            { number: 3, words: words("Third"), children: [] },
            { number: 7, words: words("Seventh"), children: [] },
          ],
        },
      },
    ]);
  });

  it("draws a narrow table as a table", () => {
    expect(formatted("| Bar | Chord |\n|---|:---:|\n| 1 | **Am** |\n| 2 | F |")).toEqual([
      { table: { header: [words("Bar"), words("Chord")], rows: [[words("1"), [{ bold: words("Am") }]], [words("2"), words("F")]] } },
    ]);
  });

  it("draws a table too wide for the panel as lines", () => {
    expect(formatted("| A | B | C | D |\n|---|---|---|---|\n| 1 | 2 | 3 | 4 |")).toEqual([
      { wideTable: { header: [words("A"), words("B"), words("C"), words("D")], rows: [[words("1"), words("2"), words("3"), words("4")]] } },
    ]);
  });

  it("keeps only the cells a row wrote in a table too wide for the panel", () => {
    expect(formatted("| A | B | C | D |\n|---|---|---|---|\n| 1 | 2 |\n|\n| 1 | | | 4 |")).toEqual([
      {
        wideTable: {
          header: [words("A"), words("B"), words("C"), words("D")],
          rows: [[words("1"), words("2")], [], [words("1"), [], [], words("4")]],
        },
      },
    ]);
  });

  it("fills a short row of a narrow table out to its columns", () => {
    expect(formatted("| A | B | C |\n|---|---|---|\n| 1 |")).toEqual([{ table: { header: [words("A"), words("B"), words("C")], rows: [[words("1"), [], []]] } }]);
  });

  it("never shows a table's pipes as raw text", () => {
    expect(plainText(formatted("| Bar | Chord |\n|---|---|\n| 1 | Am |"))).not.toMatch(/\|\s*\|/);
  });

  it("draws a table written without outer pipes as a table", () => {
    expect(formatted("a | b\n---|---\n1 | 2")).toEqual([{ table: { header: [words("a"), words("b")], rows: [[words("1"), words("2")]] } }]);
    expect(formatted("Bar | Chord\n:--- | ---:\n1 | Am\n| 2 | F |\n\nAfter.")).toEqual([
      { table: { header: [words("Bar"), words("Chord")], rows: [[words("1"), words("Am")], [words("2"), words("F")]] } },
      { paragraph: words("After.") },
    ]);
  });

  it("starts a table without outer pipes in the middle of a paragraph, and ends it at a line with no pipe", () => {
    expect(formatted("The chords:\nBar | Chord\n---|---\n1 | Am\nThat is all.")).toEqual([
      { paragraph: words("The chords:") },
      { table: { header: [words("Bar"), words("Chord")], rows: [[words("1"), words("Am")]] } },
      { paragraph: words("That is all.") },
    ]);
  });

  it("ends a table at a list item, even one with a pipe", () => {
    expect(formatted("a | b\n---|---\n- c | d")).toEqual([
      { table: { header: [words("a"), words("b")], rows: [] } },
      { list: { ordered: false, items: [{ number: null, words: words("c | d"), children: [] }] } },
    ]);
  });

  it.each(["5 | 6", "C | F | G | C", "Am | F | C | G\nthen the chorus", "C | F | G | C\nG | Am | F | C", "5 | 6\n---"])(
    "reads bars of chords %j with no divider row of their own as text",
    (text) => {
      expect(formatted(text)).toEqual([{ paragraph: words(text) }]);
    },
  );

  it("reads a divider row that does not match its header's cells as text", () => {
    expect(formatted("a | b | c\n---|---")).toEqual([{ paragraph: words("a | b | c\n---|---") }]);
    expect(formatted("a \\| b\n---|---")).toEqual([{ paragraph: words("a | b\n---|---") }]);
  });

  it("never shows a table's pipes as raw text, with outer pipes or without", () => {
    expect(plainText(formatted("a | b\n---|---\n1 | 2"))).not.toContain("|");
  });

  it("finds no closing mark inside a code span", () => {
    expect(formatted("*a `*` b*")).toEqual([{ paragraph: [{ italic: [{ text: "a " }, { code: "*" }, { text: " b" }] }] }]);
    expect(formatted("**see `x**` here**")).toEqual([{ paragraph: [{ bold: [{ text: "see " }, { code: "x**" }, { text: " here" }] }] }]);
  });

  it("keeps the marks inside a bare address", () => {
    expect(formatted("https://x.com/*foo*")).toEqual([{ paragraph: words("https://x.com/*foo*") }]);
    expect(formatted("*see https://x.com/a*b and on*")).toEqual([{ paragraph: [{ italic: words("see https://x.com/a*b and on") }] }]);
    expect(formatted("**https://x.com/a_b_c**.")).toEqual([{ paragraph: [{ bold: words("https://x.com/a_b_c") }, { text: "." }] }]);
  });

  it("closes a code block at a fence at least as long as the one that opened it", () => {
    expect(formatted("````\n```\ninside\n`````\nAfter.")).toEqual([{ code: "```\ninside" }, { paragraph: words("After.") }]);
    expect(formatted("```\nx\n````\nAfter.")).toEqual([{ code: "x" }, { paragraph: words("After.") }]);
  });

  it("reads three marks on each side as bold and italic", () => {
    expect(formatted("A ***big*** hit")).toEqual([{ paragraph: [{ text: "A " }, { italic: [{ bold: words("big") }] }, { text: " hit" }] }]);
  });

  it.each<[string, Inline[]]>([
    ["***x** y*", [{ italic: [{ bold: words("x") }, { text: " y" }] }]],
    ["***x* y**", [{ bold: [{ italic: words("x") }, { text: " y" }] }]],
    ["*x **y***", [{ italic: [{ text: "x " }, { bold: words("y") }] }]],
    ["**x *y***", [{ bold: [{ text: "x " }, { italic: words("y") }] }]],
    ["___x__ y_", [{ italic: [{ bold: words("x") }, { text: " y" }] }]],
    ["_x __y___", [{ italic: [{ text: "x " }, { bold: words("y") }] }]],
    ["___x_ y__", [{ bold: [{ italic: words("x") }, { text: " y" }] }]],
    ["__x _y___", [{ bold: [{ text: "x " }, { italic: words("y") }] }]],
    ["A ***loud** hit* here", [{ text: "A " }, { italic: [{ bold: words("loud") }, { text: " hit" }] }, { text: " here" }]],
  ])("reads three marks meeting closers of one and two, %s, as CommonMark does", (reply, paragraph) => {
    expect(formatted(reply)).toEqual([{ paragraph }]);
  });

  it.each<[string, Inline[]]>([
    ["*a ***b***", [{ text: "*a " }, { italic: [{ bold: words("b") }] }]],
    ["*x***", words("*x***")],
    ["*a ***b*** c*", [{ italic: [{ text: "a " }, { italic: [{ bold: words("b") }] }, { text: " c" }] }]],
    ["***x** y", [{ bold: words("*x") }, { text: " y" }]],
    ["***Note:** see *this* here", [{ bold: words("*Note:") }, { text: " see " }, { italic: words("this") }, { text: " here" }]],
    ["*x \\**y***", words("*x **y***")],
    ["*x `**`y***", [{ text: "*x " }, { code: "**" }, { text: "y***" }]],
  ])("keeps the reading of %s", (reply, paragraph) => {
    expect(formatted(reply)).toEqual([{ paragraph }]);
  });

  it("reads double underscores around a word as bold, as CommonMark and GitHub do", () => {
    expect(formatted("__init__")).toEqual([{ paragraph: [{ bold: words("init") }] }]);
  });

  it("keeps a plain reply's line breaks inside one paragraph", () => {
    expect(formatted("First line.\nSecond line.\n\nNew thought.")).toEqual([{ paragraph: words("First line.\nSecond line.") }, { paragraph: words("New thought.") }]);
  });
});

describe("reading a reply while it arrives", () => {
  const replies = [
    SONG_REVIEW,
    "Use *a little* swing, `5 * 3` ticks, and **no more**.\n\n## Next\n| Bar | Chord |\n|---|---|\n| 1 | Am |\n\n```\ncode **here**\n```\n1. One\n   - inner\n2. [Two](https://example.com)",
    "C#, bar_3, ii–V–I, #1. Then 1. at the start. 5 * 3 \\* 2",
    "Try *3 against 2.\nNext _bar_3 is here and don`t go\n**bold\nacross**",
    "| a | b |\n|---|---|\n| 1 | 2 | 3 |\n\n* * *\nEnd.",
    "A ***loud** hit* and *soft **low*** and **x *y*** then ***z* w** end.",
  ];

  it.each(replies)("never throws or takes back a shown letter, fed a character at a time: %#", (reply) => {
    let before = "";
    for (let end = 0; end <= reply.length; end += 1) {
      const now = letters(plainText(formatted(reply.slice(0, end), true)));
      expect(now.startsWith(before)).toBe(true);
      before = now;
    }
    expect(before).toBe(letters(plainText(formatted(reply))));
  });

  it.each(replies)("reads a whole reply the same while arriving as once finished: %#", (reply) => {
    expect(formatted(reply, true)).toEqual(formatted(reply));
  });

  it("shows a half-written bold as bold, not as asterisks", () => {
    expect(formatted("**What I'd ch", true)).toEqual([{ paragraph: [{ bold: words("What I'd ch") }] }]);
  });

  it("reads a half-written mix of three marks as before until its last closer arrives", () => {
    expect(formatted("***loud** hi", true)).toEqual([{ paragraph: [{ bold: words("*loud") }, { text: " hi" }] }]);
    expect(formatted("***loud** hit* n", true)).toEqual([{ paragraph: [{ italic: [{ bold: words("loud") }, { text: " hit" }] }, { text: " n" }] }]);
    expect(formatted("*soft **low**", true)).toEqual([{ paragraph: [{ text: "*soft " }, { bold: words("low") }] }]);
    expect(formatted("*soft **low*** n", true)).toEqual([{ paragraph: [{ italic: [{ text: "soft " }, { bold: words("low") }] }, { text: " n" }] }]);
  });

  it("leaves a shown line as it was when the next line starts without closing its mark", () => {
    const shownFirst = formatted("Try *3 against 2.", true);
    expect(formatted("Try *3 against 2.\nNext", true)).toEqual([{ paragraph: words("Try *3 against 2.\nNext") }]);
    expect(shownFirst).toEqual([{ paragraph: words("Try *3 against 2.") }]);
    expect(formatted("don`t go", true)).toEqual([{ paragraph: words("don`t go") }]);
  });

  it("keeps a half-written bold running across a paragraph's lines", () => {
    expect(formatted("**bold\nacr", true)).toEqual([{ paragraph: [{ bold: words("bold\nacr") }] }]);
    expect(formatted("**bold\nacross**", true)).toEqual([{ paragraph: [{ bold: words("bold\nacross") }] }]);
  });

  it("holds back a mark until the next character says what it is", () => {
    expect(formatted("5 *", true)).toEqual([{ paragraph: words("5 ") }]);
    expect(formatted("5 * ", true)).toEqual([{ paragraph: words("5 * ") }]);
  });

  const typedOut = (reply: string) => Array.from({ length: reply.length + 1 }, (_, end) => formatted(reply.slice(0, end), true));

  it("shows a table without outer pipes as text until its divider row turns it into a table, and never shows the divider's dashes", () => {
    const reply = "Chords:\nBar | Chord\n---|:---:\n1 | Am\n2 | F\n\nDone.";
    const shown = typedOut(reply);
    expect(formatted("Chords:\nBar | Chord\n--", true)).toEqual([{ paragraph: words("Chords:\nBar | Chord") }]);
    expect(formatted("Chords:\nBar | Chord\n---|", true)).toEqual([{ paragraph: words("Chords:\nBar | Chord") }]);
    expect(formatted("Chords:\nBar | Chord\n---|-", true)).toEqual([{ paragraph: words("Chords:") }, { table: { header: [words("Bar"), words("Chord")], rows: [] } }]);
    expect(shown.map((blocks) => plainText(blocks))).not.toContainEqual(expect.stringContaining("-"));
    const firstTable = shown.findIndex((blocks) => blocks.some((block) => "table" in block));
    expect(shown.slice(firstTable).every((blocks) => blocks.some((block) => "table" in block))).toBe(true);
    expect(shown.at(-1)).toEqual(formatted(reply));
  });

  it("holds a line after a table until its pipe or its end says whether it is a row", () => {
    const table = { header: [words("a"), words("b")], rows: [[words("1"), words("2")]] };
    expect(formatted("a | b\n---|---\n1", true)).toEqual([{ table: { header: table.header, rows: [] } }]);
    expect(formatted("a | b\n---|---\n1 | 2", true)).toEqual([{ table }]);
    expect(formatted("a | b\n---|---\n1 | 2\nThat", true)).toEqual([{ table }]);
    expect(formatted("a | b\n---|---\n1 | 2\nThat\n", true)).toEqual([{ table }, { paragraph: words("That") }]);
  });

  it("shows a line after a table with outer pipes as it is written, as before", () => {
    expect(formatted("| a | b |\n|---|---|\n| 1 | 2 |\nThen a", true)).toEqual([
      { table: { header: [words("a"), words("b")], rows: [[words("1"), words("2")]] } },
      { paragraph: words("Then a") },
    ]);
  });

  it("shows bars of chords as they are written, without waiting for the next line", () => {
    expect(formatted("Try C | F | G", true)).toEqual([{ paragraph: words("Try C | F | G") }]);
  });

  const PIECES = ["a", "b", "5", " ", " | ", "|", "-", "---", ":", "\n", "\n\n", "*", "**", "_", "`", "```", "\\", "#", "- ", "1. ", "https://x.co/"];

  function randomReplies(count: number, seed: number): string[] {
    let state = seed;
    const next = (below: number) => {
      state = (state * 1_103_515_245 + 12_345) % 2_147_483_648;
      return state % below;
    };
    return Array.from({ length: count }, () => Array.from({ length: 4 + next(24) }, () => PIECES[next(PIECES.length)]).join(""));
  }

  it("never takes back a shown letter in random text of pipes, dashes and marks, fed a character at a time", () => {
    for (const reply of randomReplies(400, 356)) {
      let before = "";
      for (const blocks of typedOut(reply)) {
        const now = letters(plainText(blocks));
        expect(now.startsWith(before), JSON.stringify(reply)).toBe(true);
        before = now;
      }
    }
  });

  it("holds back a table's first line until the next line says whether it is one", () => {
    expect(formatted("Chords:\n| Bar | Chord |", true)).toEqual([{ paragraph: words("Chords:") }]);
  });

  it("leaves the lines above as they were when a half-written mark arrives", () => {
    const above = formatted("Two things.\n\n- First", true).slice(0, 1);
    expect(formatted("Two things.\n\n- First\n- **Sec", true).slice(0, 1)).toEqual(above);
  });
});

const manyColumnsAndShortRows = (columns: number, rows: number) => `${"|".repeat(columns + 1)}\n|${"-|".repeat(columns)}\n${"|\n".repeat(rows)}`;

const cellsIn = (blocks: Block[]) =>
  blocks.reduce((cells, block) => {
    const table = "table" in block ? block.table : "wideTable" in block ? block.wideTable : null;
    return table === null ? cells : cells + table.header.length + table.rows.reduce((inRows, row) => inRows + row.length, 0);
  }, 0);

describe("reading a long saved reply", () => {
  const TWO_SECONDS = 2_000;
  const longReplies: [string, string][] = [
    ["openers with no closers", "*a ".repeat(50_000)],
    ["underscores with no closers", "_a ".repeat(50_000)],
    ["bold openers with no closers", "**a ".repeat(40_000)],
    ["brackets with no link", "[".repeat(150_000)],
    ["links with no address end", "[a](".repeat(80_000)],
    ["a heading line ending in spaces", `# x${" ".repeat(100_000)}y`],
    ["a list item line of spaces", `- ${" ".repeat(200_000)}`],
    ["openers with code spans between", "*a `*` ".repeat(30_000)],
    ["openers inside addresses", "*https://x.co/*a ".repeat(20_000)],
    ["lines with pipes and no divider row", "C | F | G | C\n".repeat(50_000)],
    ["a table without outer pipes of many rows", `a | b\n---|---\n${"1 | 2\n".repeat(100_000)}`],
    ["a table of many columns and many short rows", manyColumnsAndShortRows(8_000, 8_000)],
  ];

  it.each(longReplies)("formats %s within two seconds", (_, reply) => {
    const started = performance.now();
    formatted(reply);
    expect(performance.now() - started).toBeLessThan(TWO_SECONDS);
  });

  it("builds no more cells for a table of many columns than its text has characters", () => {
    const reply = manyColumnsAndShortRows(200, 200);
    expect(cellsIn(formatted(reply))).toBeLessThanOrEqual(reply.length);
  });

  it.each([
    ["italic openers before one closing run of three", `${"*a ".repeat(40_000)}**b***`],
    ["many closing runs of three", "*a **b*** ".repeat(30_000)],
    ["closing runs of three with no inner opener", "*a b*** ".repeat(30_000)],
    ["openers of three with mixed closers", "***a** b* ".repeat(30_000)],
    ["openers of three with only inner closers", "***a** b ".repeat(30_000)],
  ])("formats %s within two seconds", (_, reply) => {
    const started = performance.now();
    formatted(reply);
    expect(performance.now() - started).toBeLessThan(TWO_SECONDS);
  });

  it("formats a reply still arriving with many unfinished bold marks within two seconds", () => {
    const started = performance.now();
    expect(() => formatted("**a ".repeat(20_000), true)).not.toThrow();
    expect(performance.now() - started).toBeLessThan(TWO_SECONDS);
  });

  it.each([
    ["a long run of marks", `${"*".repeat(150_000)}a`],
    ["a table's first line before a long line", `| a\n${" ".repeat(150_000)}x`],
    ["many lines that might start a table", "|a\n".repeat(300_000)],
    ["many lines with pipes", "a | b\n".repeat(300_000)],
  ])("formats %s still arriving within two seconds", (_, reply) => {
    const started = performance.now();
    formatted(reply, true);
    expect(performance.now() - started).toBeLessThan(TWO_SECONDS);
  });
});
