import { describe, expect, it } from "vitest";

import { said, saidIfQuiet, saidInPlaceOfOwn } from "./notice";
import { exportWordsShown, finishedNotice } from "./useExportNotice";

const words = "Exporting to “Song Export”…";

describe("export words on the notice line", () => {
  it("replace the export's own words, and only those", () => {
    expect(exportWordsShown(words, true, false)).toEqual(saidInPlaceOfOwn("exporting", words));
  });

  it("show on an empty line when the export has said nothing yet", () => {
    expect(exportWordsShown(words, false, false)).toEqual(saidIfQuiet("exporting", words));
  });

  it("replace any notice once an export has started since the export last spoke", () => {
    expect(exportWordsShown(words, true, true)).toEqual(said("exporting", words));
  });

  it("finish with Show in Finder when there is a file to show", () => {
    expect(finishedNotice({ words: "Exported.", inFinder: "/Song.mid" })).toEqual(said("export finished", "Exported.", { type: "showInFinder", path: "/Song.mid" }));
    expect(finishedNotice({ words: "Could not export.", inFinder: null })).toEqual(said("export finished", "Could not export."));
  });
});
