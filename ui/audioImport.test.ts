import { describe, expect, it } from "vitest";

import { AUDIO, type ProjectView, type TrackView } from "./bridge";
import { importPlace } from "./audioImport";
import { project } from "./testing/rollFixture";

const audioTrack: TrackView = { ...project.tracks[0], id: 7, name: "Vocals", sound: AUDIO, clips: [] };
const withVocals: ProjectView = { ...project, tracks: [...project.tracks, audioTrack] };

describe("where imported audio goes", () => {
  it("goes on the audio track the editor shows, at the playhead's bar", () => {
    expect(importPlace(withVocals, 7, 2 * project.ticksPerBar + 10)).toEqual({ trackId: 7, bar: 3 });
  });

  it("goes on a new track when the editor shows a track that plays notes, or none", () => {
    expect(importPlace(withVocals, project.tracks[0].id, 0)).toEqual({ trackId: null, bar: 1 });
    expect(importPlace(withVocals, null, project.ticksPerBar - 1)).toEqual({ trackId: null, bar: 1 });
  });
});
