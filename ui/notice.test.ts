import { describe, expect, it } from "vitest";

import { cleared, emptied, joined, letGo, noticeAfter, refusal, said, saidIfQuiet, saidInPlaceOfOwn, type Notice, type NoticeEvent } from "./notice";

const exporting: Notice = { from: "export", words: "Exporting to “Song Export”…" };
const deleted: Notice = { from: "track deleted", words: "Deleted “Bass”. ⌘Z brings it back." };
const clipNotPasted: Notice = { from: refusal("Could not paste the clip"), words: "Could not paste the clip: no room" };
const notesNotPasted: Notice = { from: refusal("Could not paste"), words: "Could not paste: no room" };
const stopped: Notice = { from: "plugin stopped", words: "The plugin on “Keys” stopped.", action: { type: "teach" } };

const table: [string, Notice | null, NoticeEvent, Notice | null][] = [
  ["a notice said shows on an empty line", null, said("export", exporting.words), exporting],
  ["a newer notice replaces any other", deleted, said("export", exporting.words), exporting],
  ["a notice comes with its button", null, said(stopped.from, stopped.words, stopped.action), stopped],
  ["a sayer clears its own", deleted, cleared("track deleted"), null],
  ["a sayer clears any of its own names", notesNotPasted, cleared(refusal("Could not duplicate"), refusal("Could not paste")), null],
  ["a sayer leaves another's in place", deleted, cleared("export"), deleted],
  ["one replaced clears nothing", exporting, cleared("track deleted"), exporting],
  ["a heading that begins another's clears only its own", clipNotPasted, cleared(refusal("Could not paste")), clipNotPasted],
  ["clearing an empty line leaves it empty", null, cleared("export"), null],
  ["letting go keeps the words, with neither button nor claim", stopped, letGo("plugin stopped", "plugin"), { from: "plugin", words: stopped.words }],
  ["letting go of another's changes nothing", deleted, letGo("plugin stopped", "plugin"), deleted],
  ["emptying clears whoever said it", stopped, emptied, null],
  ["said if quiet shows on an empty line", null, saidIfQuiet("export", exporting.words), exporting],
  ["said if quiet leaves another's in place", deleted, saidIfQuiet("export", exporting.words), deleted],
  ["said in place of its own replaces its own", exporting, saidInPlaceOfOwn("export", "Still exporting…"), { from: "export", words: "Still exporting…" }],
  ["said in place of its own leaves another's", deleted, saidInPlaceOfOwn("export", "Still exporting…"), deleted],
  ["said in place of its own does not come back once dismissed", null, saidInPlaceOfOwn("export", "Still exporting…"), null],
  ["joined shows alone on an empty line", null, joined("settings set aside", "Settings were set aside."), { from: "settings set aside", words: "Settings were set aside." }],
  [
    "joined adds its words after another's, and the whole is the joiner's, with no button",
    stopped,
    joined("settings set aside", "Settings were set aside."),
    { from: "settings set aside", words: "The plugin on “Keys” stopped. Settings were set aside." },
  ],
];

describe("the notice line after", () => {
  it.each(table)("%s", (_rule, now, event, next) => {
    expect(noticeAfter(now, event)).toEqual(next);
  });
});

describe("a refusal's name", () => {
  it("is its heading's, apart from any other sayer's", () => {
    expect(refusal("Could not paste")).toBe(refusal("Could not paste"));
    expect(refusal("Could not paste")).not.toBe(refusal("Could not paste the clip"));
    expect(refusal("export")).not.toBe("export");
  });
});
