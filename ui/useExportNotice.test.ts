import { describe, expect, it } from "vitest";

import { exportWordsMayReplace } from "./useExportNotice";

describe("export words in place of the notice", () => {
  it("replace the export's own words", () => {
    expect(exportWordsMayReplace("Exporting to “Song Export”…", "Exporting to “Song Export”…", false)).toBe(true);
  });

  it("leave a notice from something else alone", () => {
    expect(exportWordsMayReplace("Track deleted", "Exporting to “Song Export”…", false)).toBe(false);
    expect(exportWordsMayReplace(null, "Exporting to “Song Export”…", false)).toBe(false);
  });

  it("replace any notice once an export has started since the export last spoke", () => {
    expect(exportWordsMayReplace("Track deleted", null, true)).toBe(true);
  });
});
