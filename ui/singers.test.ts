import { describe, expect, it } from "vitest";

import { exportTrackWords, singerPlaying } from "./singers";

describe("a track's export follows the singer its plugin is", () => {
  it("names Synthesizer V or Vocaloid by the plugin's published name, whatever its case", () => {
    expect(exportTrackWords("Synthesizer V Studio 2")).toBe("Export for Synthesizer V…");
    expect(exportTrackWords("VOCALOID AU")).toBe("Export for Vocaloid…");
    expect(singerPlaying("synthesizer v studio 2 pro")?.singer).toBe("Synthesizer V");
  });

  it("is plain MIDI for any other plugin or none", () => {
    expect(exportTrackWords("DLSMusicDevice")).toBe("Export Track as MIDI…");
    expect(exportTrackWords("")).toBe("Export Track as MIDI…");
    expect(singerPlaying("Synthesizer One")).toBeNull();
  });
});
