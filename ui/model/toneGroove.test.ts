import { describe, expect, it } from "vitest";

import type { LensBlend } from "../bridge";
import { BLEND_LIMIT } from "./lenses";
import { grooveOffer, grooveSuggested, measuredFeel, measuredGroove, toneLensChoice, toneLensOf } from "./toneGroove";

const lensAccepted = (choices: Parameters<typeof toneLensChoice>[0]) => toneLensChoice(choices).accepted;

const swungEighths = { step: "1/8", percent: 64 } as const;
const straightEighths = { step: "1/8", percent: 50 } as const;
const swungSixteenths = { step: "1/16", percent: 58 } as const;

const jazzMetal: LensBlend = { name: "Jazz-metal", parts: ["jazz.harmony", "metal.groove"] };
const gone: LensBlend = { name: "Gone", parts: ["polka.groove"] };
const saved = [jazzMetal, gone];

describe("the feel measured from the tone's swing", () => {
  it("reads 8ths swung from 58 % and straight below it", () => {
    expect(measuredFeel(swungEighths)).toBe("swung");
    expect(measuredFeel({ step: "1/8", percent: 58 })).toBe("swung");
    expect(measuredFeel({ step: "1/8", percent: 57 })).toBe("straight");
    expect(measuredFeel(straightEighths)).toBe("straight");
  });

  it("says nothing of the 8ths from 16ths or from no swing read", () => {
    expect(measuredFeel(swungSixteenths)).toBeNull();
    expect(measuredFeel(null)).toBeNull();
  });
});

describe("the Groove & drums part a measured tempo and swing suggest", () => {
  it("suggests Hip-hop's groove at 90 bpm, with its reason in one sentence", () => {
    const groove = measuredGroove(90, swungSixteenths);

    expect(groove).toEqual({
      part: "hip-hop.groove",
      why: "Your examples run at 90 bpm; Hip-hop's Groove & drums runs at 85–95 bpm or 140–160 bpm.",
    });
  });

  it("suggests nothing for straight 8ths alone, the feel of most music, though Metal's groove is tagged straight: at a tempo no groove names, or none read", () => {
    expect(measuredGroove(175, straightEighths)).toBeNull();
    expect(measuredGroove(105, straightEighths)).toBeNull();
    expect(measuredGroove(72, straightEighths)).toBeNull();
    expect(measuredGroove(null, straightEighths)).toBeNull();
  });

  it("gives straight 8ths the groove whose tempo they meet: House's at 124, Dubstep's at 137, Hip-hop's at 142, never Metal's", () => {
    expect(measuredGroove(124, straightEighths)?.part).toBe("house.groove");
    expect(measuredGroove(137, straightEighths)?.part).toBe("dubstep.groove");
    expect(measuredGroove(142, straightEighths)?.part).toBe("hip-hop.groove");
    expect(measuredGroove(160, straightEighths)?.part).toBe("hip-hop.groove");
  });

  it("puts a swung feel met above a tempo met, the rarer sign: swung 8ths at 90, 124 and 138 bpm get Jazz's groove, not Hip-hop's, House's or Dubstep's", () => {
    expect(measuredGroove(90, swungEighths)).toEqual({
      part: "jazz.groove",
      why: "Your examples play swung 8ths; Jazz's Groove & drums is swung.",
    });
    expect(measuredGroove(124, swungEighths)?.part).toBe("jazz.groove");
    expect(measuredGroove(138, swungEighths)?.part).toBe("jazz.groove");
  });

  it("suggests Jazz's groove for swung 8ths at a tempo no groove names", () => {
    expect(measuredGroove(105, swungEighths)).toEqual({
      part: "jazz.groove",
      why: "Your examples play swung 8ths; Jazz's Groove & drums is swung.",
    });
  });

  it("leaves out a groove the measurement contradicts: swung 8ths at 175 bpm are not Metal's", () => {
    expect(measuredGroove(175, swungEighths)?.part).toBe("jazz.groove");
  });

  it("goes to lens order when two grooves meet as much: swung 8ths at 105 bpm meet Jazz's and Blues's swing, and Jazz comes first", () => {
    expect(measuredGroove(105, swungEighths)?.part).toBe("jazz.groove");
  });

  it("suggests nothing when no groove's tags are met", () => {
    expect(measuredGroove(105, null)).toBeNull();
    expect(measuredGroove(null, null)).toBeNull();
    expect(measuredGroove(105, swungSixteenths)).toBeNull();
  });

  it("suggests House's groove at 124 bpm, within the range its sources give", () => {
    expect(measuredGroove(124, null)).toEqual({
      part: "house.groove",
      why: "Your examples run at 124 bpm; House's Groove & drums runs at 115–130 bpm.",
    });
  });

  it("suggests Dubstep's groove at 138 bpm, its full-time count, and at 140, where trap's range also holds, Hip-hop's, first in lens order", () => {
    expect(measuredGroove(138, null)).toEqual({
      part: "dubstep.groove",
      why: "Your examples run at 138 bpm; Dubstep's Groove & drums runs at 135–145 bpm.",
    });
    expect(measuredGroove(140, null)?.part).toBe("hip-hop.groove");
  });
});

describe("Claude's groove beside the measured one", () => {
  it("uses Claude's groove and reason when its tags fit the measurement", () => {
    const claude = { lens: "rnb-gospel", why: "Swung 16ths at 100 bpm with the clap on 2 and 4." };

    expect(grooveSuggested(claude, 100, swungSixteenths)).toEqual({ part: "rnb-gospel.groove", why: claude.why });
  });

  it("falls back to the measured groove when Claude's contradicts the tempo or swing", () => {
    expect(grooveSuggested({ lens: "house", why: "Four on the floor." }, 90, swungSixteenths)?.part).toBe("hip-hop.groove");
    expect(grooveSuggested({ lens: "metal", why: "Fast." }, 90, swungEighths)?.part).toBe("jazz.groove");
    expect(grooveSuggested({ lens: "jazz", why: "Swing." }, 124, straightEighths)?.part).toBe("house.groove");
  });

  it("falls back when Claude names no lens with a groove, gives no reason, or gives none at all", () => {
    expect(grooveSuggested({ lens: "classical", why: "Strings." }, 90, null)?.part).toBe("hip-hop.groove");
    expect(grooveSuggested({ lens: "pop", why: "" }, 90, null)?.part).toBe("hip-hop.groove");
    expect(grooveSuggested(null, 90, null)?.part).toBe("hip-hop.groove");
    expect(grooveSuggested(null, 105, null)).toBeNull();
  });

  it("follows the card's tempo: Claude's pick made at 90 bpm gives way when double, 180, is chosen, to nothing, as straight 8ths alone suggest no groove", () => {
    expect(grooveSuggested({ lens: "hip-hop", why: "Boom bap." }, 180, straightEighths)).toBeNull();
  });
});

describe("a lens the tone card offers by name", () => {
  it("is a built-in lens by its id, or a saved lens's copy by its name in any case", () => {
    expect(toneLensOf("jazz", saved)).toBe("jazz");
    expect(toneLensOf("jazz-METAL", saved)).toEqual(jazzMetal);
    expect(toneLensOf("Gone", saved)).toBeUndefined();
    expect(toneLensOf("Nobody's", saved)).toBeUndefined();
  });
});

describe("the lens accepted with a suggested groove", () => {
  const hipHopGroove = { part: "hip-hop.groove", why: "Boom bap." };

  it("replaces the groove of the lens the card sets, as a blend named by its parts", () => {
    const offer = grooveOffer("jazz", hipHopGroove);

    expect(offer.state).toBe("offered");
    const lens = offer.state === "offered" ? offer.lens : null;
    expect(lens?.parts).toEqual(["jazz.harmony", "jazz.melody", "hip-hop.groove", "jazz.bass"]);
    expect(lens?.name).toBe("Jazz harmony, Jazz melody, Hip-hop groove & drums, Jazz bass");
  });

  it("replaces a saved lens's groove, adds one to a lens without, and stands alone with no lens", () => {
    const offered = (base: Parameters<typeof grooveOffer>[0]) => {
      const offer = grooveOffer(base, hipHopGroove);
      return offer.state === "offered" ? offer.lens.parts : offer.state;
    };

    expect(offered(jazzMetal)).toEqual(["jazz.harmony", "hip-hop.groove"]);
    expect(offered("classical")).toEqual(["classical.harmony", "classical.melody", "hip-hop.groove"]);
    expect(offered(null)).toEqual(["hip-hop.groove"]);
  });

  it("is not offered when the lens already has that groove", () => {
    expect(grooveOffer("hip-hop", hipHopGroove)).toEqual({ state: "hidden" });
    expect(grooveOffer({ name: "Mine", parts: ["jazz.harmony", "hip-hop.groove"] }, hipHopGroove)).toEqual({ state: "hidden" });
    expect(grooveOffer("jazz", null)).toEqual({ state: "hidden" });
  });

  it("is held back, saying why, when the blend would pass the blend limit", () => {
    const big: LensBlend = { name: "Heavy", parts: ["metal.harmony", "jazz.melody", "hip-hop.bass", "hip-hop.form", "metal.sound"] };
    const offer = grooveOffer(big, { part: "metal.groove", why: "Fast." });

    expect(offer.state).toBe("too big");
    expect(offer.state === "too big" ? offer.said : "").toMatch(new RegExp(`^With Heavy's other parts this blend is about \\d+ tokens, over ${BLEND_LIMIT}: build it in the Lenses panel's blend grid\\.$`));
  });

  it("sets the card's lens, the groove's blend when ticked, and nothing when neither is ticked", () => {
    const project = "pop";
    const latin = { ticked: true, id: "latin" };
    const none = { ticked: false, id: null };

    expect(lensAccepted({ lens: latin, grooveTicked: false, groove: hipHopGroove, saved, project })).toEqual({ lensChanged: true, lens: "latin" });
    expect(lensAccepted({ lens: { ticked: true, id: "Jazz-metal" }, grooveTicked: false, groove: null, saved, project })).toEqual({ lensChanged: true, lens: jazzMetal });
    expect(lensAccepted({ lens: none, grooveTicked: false, groove: hipHopGroove, saved, project })).toEqual({ lensChanged: false, lens: null });
    const kept = lensAccepted({ lens: none, grooveTicked: true, groove: hipHopGroove, saved, project });
    expect(kept.lensChanged).toBe(true);
    expect(kept.lens).toMatchObject({ parts: expect.arrayContaining(["pop.harmony", "hip-hop.groove"]) });
    expect(lensAccepted({ lens: latin, grooveTicked: true, groove: hipHopGroove, saved, project }).lens).toMatchObject({ parts: expect.arrayContaining(["latin.harmony", "hip-hop.groove"]) });
  });

  it("leaves the lens as it is when the card's lens can't be found", () => {
    expect(lensAccepted({ lens: { ticked: true, id: "Nobody's" }, grooveTicked: false, groove: null, saved, project: "pop" })).toEqual({ lensChanged: false, lens: null });
  });

  it("ignores a ticked groove that is not offered", () => {
    expect(lensAccepted({ lens: { ticked: true, id: "hip-hop" }, grooveTicked: true, groove: hipHopGroove, saved, project: null })).toEqual({ lensChanged: true, lens: "hip-hop" });
  });
});
