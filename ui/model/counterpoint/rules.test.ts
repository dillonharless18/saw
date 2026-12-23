import { describe, expect, it } from "vitest";
import { LENSES } from "../lenses";
import { LENS_DEFAULT, LENS_RULES, RULE_IDS, RULE_SETS, rulesFor } from "./rules";

describe("which voice-leading rules apply", () => {
  it("has rules for every lens", () => {
    expect(LENSES.map(({ id }) => id).filter((id) => LENS_RULES[id] === undefined)).toEqual([]);
  });

  it("takes the lens's rule set when none is asked for, and common practice with no lens", () => {
    expect(rulesFor(LENS_DEFAULT, "classical").ruleSet.id).toBe("common_practice");
    expect(rulesFor(LENS_DEFAULT, "pop").ruleSet.id).toBe("loose");
    expect(rulesFor(LENS_DEFAULT, null)).toMatchObject({ ruleSet: { id: "common_practice" }, lensName: null, setAside: [] });
    expect(rulesFor(LENS_DEFAULT, { name: "Rock harmony, Jazz bass", parts: ["rock.harmony", "jazz.bass"] })).toEqual({ ...rulesFor(LENS_DEFAULT, "rock"), lensName: "Rock harmony, Jazz bass" });
    expect(rulesFor(LENS_DEFAULT, { name: "Metal groove & drums", parts: ["metal.groove"] })).toEqual({ ...rulesFor(LENS_DEFAULT, null), lensName: "Metal groove & drums" });
    expect(rulesFor(LENS_DEFAULT, "no such lens").lensName).toBeNull();
  });

  it("never applies a rule the lens sets aside, whatever rule set is asked for", () => {
    const rock = rulesFor("strict", "rock");
    expect(rock.setAside).toEqual(["parallel_fifths", "parallel_octaves", "hidden_fifths", "hidden_octaves"]);
    expect(Object.keys(rock.rules.scopes)).not.toContain("parallel_fifths");
    expect(Object.keys(rock.rules.scopes)).toContain("voice_crossing");
    expect(rulesFor("loose", "jazz")).toMatchObject({ setAside: ["parallel_fifths", "parallel_octaves"], rules: { scopes: {} } });
  });

  it("lets hip-hop's 808 and the bassline an octave above it move in parallel", () => {
    expect(rulesFor(LENS_DEFAULT, "hip-hop")).toMatchObject({
      ruleSet: { id: "loose" },
      lensName: "Hip-hop",
      setAside: ["parallel_fifths", "parallel_octaves"],
      rules: { scopes: {} },
    });
  });

  it("lets r&b and gospel's chromatic chains of dominant 7ths move in parallel, as jazz does", () => {
    expect(LENS_RULES["rnb-gospel"]).toEqual(LENS_RULES.jazz);
    expect(rulesFor(LENS_DEFAULT, "rnb-gospel").lensName).toBe("R&B & Gospel");
  });

  it("lets latin's montuno, doubled in octaves, move in parallel", () => {
    expect(LENS_RULES.latin).toEqual(LENS_RULES["hip-hop"]);
    expect(rulesFor(LENS_DEFAULT, "latin").lensName).toBe("Latin");
  });

  it("gives house electronic's rules, as house is one of electronic's genres and no house source read teaches voice leading", () => {
    expect(LENS_RULES.house).toEqual(LENS_RULES.electronic);
    expect(rulesFor(LENS_DEFAULT, "house").lensName).toBe("House");
  });

  it("gives dubstep electronic's rules, as no dubstep source read teaches voice leading", () => {
    expect(LENS_RULES.dubstep).toEqual(LENS_RULES.electronic);
    expect(rulesFor(LENS_DEFAULT, "dubstep").lensName).toBe("Dubstep");
  });

  it("gives afrobeats electronic's rules, as no afrobeats or amapiano source read teaches voice leading", () => {
    expect(LENS_RULES.afrobeats).toEqual(LENS_RULES.electronic);
    expect(rulesFor(LENS_DEFAULT, "afrobeats").lensName).toBe("Afrobeats");
  });

  it("gives reggae electronic's rules, as no reggae source read teaches voice leading and its skank's triads move as shapes", () => {
    expect(LENS_RULES.reggae).toEqual(LENS_RULES.electronic);
    expect(rulesFor(LENS_DEFAULT, "reggae").lensName).toBe("Reggae");
  });

  it("gives scoring pop's rules, as no scoring source read teaches voice leading and its doublings are octaves of one line", () => {
    expect(LENS_RULES.scoring).toEqual(LENS_RULES.pop);
    expect(rulesFor(LENS_DEFAULT, "scoring").lensName).toBe("Scoring");
  });

  it("gives prog metal metal's rules, as its riffs start from the same power chords, parallel fifths by design", () => {
    expect(LENS_RULES["prog-metal"]).toEqual(LENS_RULES.metal);
    expect(rulesFor(LENS_DEFAULT, "prog-metal").lensName).toBe("Prog Metal");
  });

  it("lets metal's power chords, root and fifth, move in parallel, as rock does", () => {
    expect(LENS_RULES.metal).toEqual(LENS_RULES.rock);
    expect(rulesFor(LENS_DEFAULT, "metal").lensName).toBe("Metal");
  });

  it("lets the blues' power chords, root and fifth, move in parallel between I, IV and V, as rock does", () => {
    expect(LENS_RULES.blues).toEqual(LENS_RULES.rock);
    expect(rulesFor(LENS_DEFAULT, "blues").lensName).toBe("Blues");
  });

  it("judges singers' ranges only in strict counterpoint or under the Classical lens", () => {
    expect(rulesFor("common_practice", null).rules.scopes.out_of_range).toBeUndefined();
    expect(rulesFor("strict", null).rules.scopes.out_of_range).toBe("every");
    expect(rulesFor(LENS_DEFAULT, "classical").rules.scopes.out_of_range).toBe("every");
  });

  it("reads the rule sets as data", () => {
    expect(Object.keys(RULE_SETS.strict.scopes)).toEqual([...RULE_IDS]);
    expect(RULE_SETS.loose.scopes).toEqual({ parallel_fifths: "outer", parallel_octaves: "outer" });
    const onlyCrossing = { ...RULE_SETS, loose: { ...RULE_SETS.loose, scopes: { voice_crossing: "every" as const } } };
    expect(rulesFor("loose", null, onlyCrossing).rules.scopes).toEqual({ voice_crossing: "every" });
  });
});
