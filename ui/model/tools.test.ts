import { describe, expect, it } from "vitest";

import type { AudioPicked, NoteRef, Selected } from "../bridge";
import { CLAUDE_WAITS, createFakeBridge, emptyProject, settingsAsked, SOUNDS, track } from "../testing/fakeBridge";
import { NO_VIEW_CHANGE, type ViewChange } from "../viewChange";
import { changeClipTool, changeTrackTool, checkReported, claudeTools, copyBarsTool, exportTrackTool, NO_PROPOSALS, mixTrackTool, pickVariationTool, pluginControlsTool, readRegionTool, restartPluginTool, setAsideProposalsTool, setNotesBehindTool, setViewTool, setProjectTool, transformNotesTool, writeNotesTool } from "./tools";
import { TRANSFORM_OPERATION_TABLE } from "../testing/fakeToolChecks";
import { SYSTEM_PROMPT } from "../chat/systemPrompt";
import { isChatToolName } from "../chat/toolActivity";

describe("the read_region tool", () => {
  it("reads the bars the model names", async () => {
    const bridge = createFakeBridge();
    const text = await readRegionTool(bridge).run({ start_bar: 1, end_bar: 2 });
    expect(bridge.regionCalls).toEqual([{ startBar: 1, endBar: 2 }]);
    expect(text).toBe("notes in bars 1 to 2");
  });

  it("refuses input that is not two whole bar numbers the core's bar count can hold, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = readRegionTool(bridge);
    await expect(tool.run({ start_bar: 1 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ start_bar: "1", end_bar: 2 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ start_bar: 1.5, end_bar: 2 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run(null)).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ start_bar: -1, end_bar: 2 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ start_bar: 1, end_bar: 2 ** 40 })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.regionCalls).toEqual([]);
  });

  it("passes on the core's explanation of a bad range, which Tauri rejects with as a string", async () => {
    const bridge = createFakeBridge();
    bridge.region = () => {
      throw "bad bar range: start_bar 3, end_bar 2.";
    };
    await expect(readRegionTool(bridge).run({ start_bar: 3, end_bar: 2 })).rejects.toThrow(
      "bad bar range: start_bar 3, end_bar 2.",
    );
  });

  it("has a schema strict tool use accepts", () => {
    const { inputSchema } = readRegionTool(createFakeBridge()).spec;
    expect(inputSchema).toMatchObject({ required: ["start_bar", "end_bar"], additionalProperties: false });
  });
});

describe("the restart_plugin tool", () => {
  it("restarts the plugins of the track named, or of the master with no name, and gives the core's words", async () => {
    const bridge = createFakeBridge();
    const told = await restartPluginTool(bridge).run({ track: " Vocal Guide " });
    expect(bridge.restartPluginNamedCalls).toEqual([" Vocal Guide "]);
    expect(told).toBe(bridge.restartPluginTold);
    await restartPluginTool(bridge).run({ track: "" });
    expect(bridge.restartPluginNamedCalls[1]).toBe("");
  });

  it("refuses a track that is not text, without restarting anything", async () => {
    const bridge = createFakeBridge();
    await expect(restartPluginTool(bridge).run({ track: 3 })).rejects.toThrow("INVALID_INPUT: restart_plugin needs track");
    await expect(restartPluginTool(bridge).run(null)).rejects.toThrow("INVALID_INPUT: restart_plugin needs track");
    expect(bridge.restartPluginNamedCalls).toEqual([]);
  });

  it("passes on the core's refusal in words", async () => {
    const bridge = createFakeBridge();
    bridge.restartPluginNamed = async () => {
      throw 'The plugins on "Keys" are all running, so nothing was restarted.';
    };
    await expect(restartPluginTool(bridge).run({ track: "Keys" })).rejects.toThrow('The plugins on "Keys" are all running, so nothing was restarted.');
  });

  it("is not strict, as it changes nothing in the project, and asks only for the track", () => {
    const { spec } = restartPluginTool(createFakeBridge());
    expect(spec.strict).toBe(false);
    expect(spec.inputSchema).toMatchObject({ required: ["track"], additionalProperties: false });
  });
});

describe("the plugin_controls tool", () => {
  it("reads one plugin's controls, the instrument at place 0, narrowed by the words given", async () => {
    const bridge = createFakeBridge();
    const text = await pluginControlsTool(bridge).run({ track: " Bass ", place: 1, words: " gain " });
    expect(bridge.pluginControlsCalls).toEqual([{ track: "Bass", place: 1, words: "gain" }]);
    expect(text).toBe(bridge.pluginControlsListed);
    await pluginControlsTool(bridge).run({ track: "Bass", place: 0, words: "" });
    expect(bridge.pluginControlsCalls[1]).toEqual({ track: "Bass", place: 0, words: "" });
  });

  it("refuses a track or place it cannot read, without asking the core for controls", async () => {
    const bridge = createFakeBridge();
    const tool = pluginControlsTool(bridge);
    await expect(tool.run({ track: 3, place: 0, words: "" })).rejects.toThrow("INVALID_INPUT: plugin_controls needs track");
    await expect(tool.run({ track: "Bass", place: -1, words: "" })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ track: "Bass", place: 1.5, words: "" })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.pluginControlsCalls).toEqual([]);
  });

  it("passes on the core's refusal in words", async () => {
    const bridge = createFakeBridge();
    bridge.pluginControls = async () => {
      throw '"Bass" plays no instrument plugin, so it has no place 0.';
    };
    await expect(pluginControlsTool(bridge).run({ track: "Bass", place: 0, words: "" })).rejects.toThrow('"Bass" plays no instrument plugin, so it has no place 0.');
  });

  it("is a read, not a strict tool, so it costs nothing of the strict budget, and every field is required", () => {
    const { strict, inputSchema } = pluginControlsTool(createFakeBridge()).spec;
    expect(strict).toBe(false);
    expect(inputSchema).toMatchObject({ required: ["track", "place", "words"], additionalProperties: false });
  });
});

describe("the write_notes tool", () => {
  it("says a write into bars with no clip makes a clip over them when accepted", () => {
    const { description } = writeNotesTool(createFakeBridge(), () => {}).spec;

    expect(description).toContain(
      "Where the track has no clip in the bars you name, accepting makes one clip over each stretch of them that has none",
    );
  });

  it("says a sung note's line ends with its lyric in quotes, and that a line without one clears it", () => {
    const { properties } = writeNotesTool(createFakeBridge(), () => {}).spec.inputSchema as { properties: Record<string, { description: string }> };
    const notes = properties.notes;

    expect(notes.description).toContain('`5.1.000 C3 1/8 v96 "star"`');
    expect(notes.description).toMatch(/without quotes has no lyric, so leaving them off clears/);
  });

  const INPUT = { track: "Synth", start_bar: 1, end_bar: 2, notes: "1.1.000 C4 1/4 v100", summary: "A test change." };
  const OPEN_FROM_BEFORE = 7;

  it("proposes the notes, reports the proposal to the app and the summary to the model", async () => {
    const bridge = createFakeBridge();
    const proposed: (number | undefined)[] = [];
    const tool = writeNotesTool(bridge, (project) => proposed.push(project.proposal?.id));

    const result = await tool.run(INPUT);

    expect(bridge.writeCalls).toEqual([
      { track: "Synth", startBar: 1, endBar: 2, notes: "1.1.000 C4 1/4 v100", variation: null, into: null, summary: "A test change." },
    ]);
    expect(result).toBe("Proposed 0 notes.");
    expect(proposed).toEqual([1]);
  });

  it("refuses malformed input without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = writeNotesTool(bridge, () => {});
    await expect(tool.run({ ...INPUT, track: 1 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ ...INPUT, notes: ["1.1.000 C4 1/4 v100"] })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ ...INPUT, start_bar: 0 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ track: "Synth", notes: "" })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.writeCalls).toEqual([]);
  });

  it("passes on the core's explanation of bad notes and proposes nothing", async () => {
    const bridge = createFakeBridge();
    bridge.refuseWrite = "line 1 `1.1.000 H4 1/4 v100`: pitch `H4` is not a note name";
    const proposed: unknown[] = [];
    const tool = writeNotesTool(bridge, (project) => proposed.push(project));

    await expect(tool.run(INPUT)).rejects.toThrow("pitch `H4` is not a note name");
    expect(proposed).toEqual([]);
  });

  it("passes on the core's refusal of notes on an audio track, and proposes nothing", async () => {
    const bridge = createFakeBridge();
    bridge.refuseWrite =
      'nothing was written: "Vocals" is an audio track: it holds no notes, so it stays empty until audio is imported; write the notes on another track, or add one';
    const proposed: unknown[] = [];
    const tool = writeNotesTool(bridge, (project) => proposed.push(project));

    await expect(tool.run({ ...INPUT, track: "Vocals" })).rejects.toThrow('"Vocals" is an audio track: it holds no notes');
    expect(bridge.writeCalls.map((write) => write.track)).toEqual(["Vocals"]);
    expect(proposed).toEqual([]);
  });

  it("sends a labelled variation into the proposal already written for this question", async () => {
    const bridge = createFakeBridge();
    let answering: number | null = null;
    const tool = writeNotesTool(bridge, (project) => (answering = project.proposal?.id ?? null), {
      answering: () => answering,
      open: () => null,
    });

    await tool.run({ ...INPUT, variation: "busy" });
    await tool.run({ ...INPUT, variation: " sparse " });

    expect(bridge.writeCalls.map((w) => [w.variation, w.into])).toEqual([
      ["busy", null],
      ["sparse", 1],
    ]);
    expect(bridge.openProposal?.variations.map((v) => v.label)).toEqual(["busy", "sparse"]);
  });

  it("adds a variation to the set already open when asked to extend it", async () => {
    const bridge = createFakeBridge();
    const setFromAnEarlierQuestion = 7;
    const tool = writeNotesTool(bridge, () => {}, { answering: () => null, open: () => setFromAnEarlierQuestion });

    await tool.run({ ...INPUT, variation: "4", extend: true });
    await tool.run({ ...INPUT, variation: "5", extend: false });

    expect(bridge.writeCalls.map((w) => [w.variation, w.into])).toEqual([
      ["4", setFromAnEarlierQuestion],
      ["5", null],
    ]);
  });

  it("adds a write with no label to the proposal already open when asked to extend it, and to nothing when none is", async () => {
    const bridge = createFakeBridge();
    const open = writeNotesTool(bridge, () => {}, { answering: () => null, open: () => OPEN_FROM_BEFORE });
    const nothingOpen = writeNotesTool(bridge, () => {}, { answering: () => null, open: () => null });

    await open.run({ ...INPUT, variation: null, extend: true });
    await open.run({ ...INPUT, variation: null, extend: false });
    await nothingOpen.run({ ...INPUT, variation: "4", extend: true });

    expect(bridge.writeCalls.map((w) => [w.variation, w.into])).toEqual([
      [null, OPEN_FROM_BEFORE],
      [null, null],
      ["4", null],
    ]);
  });

  it("refuses an extend that is not true or false", async () => {
    const bridge = createFakeBridge();
    const tool = writeNotesTool(bridge, () => {});
    await expect(tool.run({ ...INPUT, variation: "4", extend: "yes" })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.writeCalls).toEqual([]);
  });

  it("sends a write with no label into the proposal already written for this question, so several tracks are one proposal", async () => {
    const bridge = createFakeBridge();
    let answering: number | null = null;
    const tool = writeNotesTool(bridge, (project) => (answering = project.proposal?.id ?? null), {
      answering: () => answering,
      open: () => OPEN_FROM_BEFORE,
    });

    await tool.run({ ...INPUT, track: "Drums", variation: null, extend: false });
    await tool.run({ ...INPUT, track: "Bass", variation: null, extend: false });

    expect(bridge.writeCalls.map((w) => [w.track, w.into])).toEqual([
      ["Drums", null],
      ["Bass", 1],
    ]);
    expect(bridge.proposalsOpened).toBe(1);
  });

  it("refuses a label that is not text, and takes a blank one, as models often say none, for a plain write", async () => {
    const bridge = createFakeBridge();
    const tool = writeNotesTool(bridge, () => {});
    await expect(tool.run({ ...INPUT, variation: 2 })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.writeCalls).toEqual([]);

    await tool.run({ ...INPUT, variation: "  " });
    expect(bridge.writeCalls[0]).toMatchObject({ variation: null, into: null });
  });

  it("accepts an empty string, which clears the bars", async () => {
    const bridge = createFakeBridge();
    await writeNotesTool(bridge, () => {}).run({ ...INPUT, notes: "" });
    expect(bridge.writeCalls[0].notes).toBe("");
  });
});

describe("the set_project tool", () => {
  const NOTHING = { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: null };

  it("says lengthening changes no clip, so the new bars have none until notes are written there", () => {
    const { description } = setProjectTool(createFakeBridge(), () => {}).spec;

    expect(description).toContain("Lengthening changes no clip: the new bars have no clip until notes are written there.");
  });

  it("changes the settings the model names and reports what the core did", async () => {
    const bridge = createFakeBridge();
    const applied: { step: number; changes: string[] }[] = [];
    const tool = setProjectTool(bridge, (result) => applied.push({ step: result.step, changes: result.changes }));

    const result = await tool.run({ length_bars: 8, cycle_start_bar: 7, cycle_end_bar: 8, tempo_bpm: 97.5 });

    expect(bridge.settingsCalls).toEqual([settingsAsked({ lengthBars: 8, cycleStartBar: 7, cycleEndBar: 8, tempoBpm: 97.5 })]);
    const changes = ["Length 2 → 8 bars", "Cycle → bars 7 to 8", "Tempo 120 → 97.5 bpm"];
    expect(result).toBe(`Done: ${changes.join("; ")}.`);
    expect(applied).toEqual([{ step: 1, changes }]);
  });

  it("leaves alone what is null or left out", async () => {
    const bridge = createFakeBridge();
    const tool = setProjectTool(bridge, () => {});
    await tool.run({ ...NOTHING, tempo_bpm: 100 });
    await tool.run({ length_bars: 4 });
    expect(bridge.settingsCalls).toEqual([
      settingsAsked({ tempoBpm: 100 }),
      settingsAsked({ lengthBars: 4 }),
    ]);
  });

  it("refuses malformed input without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = setProjectTool(bridge, () => {});
    const bad = [
      null,
      NOTHING,
      { ...NOTHING, length_bars: 2.5 },
      { ...NOTHING, length_bars: "8" },
      { ...NOTHING, length_bars: -1 },
      { ...NOTHING, tempo_bpm: "fast" },
      { ...NOTHING, tempo_bpm: Number.NaN },
      { ...NOTHING, cycle_start_bar: 3 },
      { ...NOTHING, cycle_end_bar: 4 },
      { ...NOTHING, cycle_start_bar: 0, cycle_end_bar: 2 },
      { ...NOTHING, loop_start_bar: 3, loop_end_bar: 4 },
      { ...NOTHING, cycle_start_bar: 4, cycle_end_bar: 4, cycle_start_beat: -1 },
      { ...NOTHING, cycle_start_bar: 4, cycle_end_bar: 4, cycle_end_beat: 2.5 },
    ];
    for (const input of bad) await expect(tool.run(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.settingsCalls).toEqual([]);
  });

  it("sets the cycle in beats of its bars, leaving a beat of 0 to the bar line", async () => {
    const bridge = createFakeBridge();
    const cycles: unknown[] = [];
    const tool = setProjectTool(bridge, (result) => cycles.push(result.project.cycleRange));

    await tool.run({ ...NOTHING, cycle_start_bar: 1, cycle_end_bar: 2, cycle_start_beat: 3, cycle_end_beat: 0 });

    expect(bridge.settingsCalls).toEqual([settingsAsked({ cycleStartBar: 1, cycleEndBar: 2, cycleStartBeat: 3 })]);
    expect(cycles).toEqual([{ startTick: 1_920, endTick: 7_680 }]);
  });

  it("turns the cycle off with cycle \"off\" and on with \"on\", and says so", async () => {
    const bridge = createFakeBridge();
    const tool = setProjectTool(bridge, () => {});

    expect(await tool.run({ ...NOTHING, cycle: "off" })).toBe("Done: Cycle on → off.");
    expect(await tool.run({ ...NOTHING, cycle: "on" })).toBe("Done: Cycle off → on.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ cycleOn: false }), settingsAsked({ cycleOn: true })]);
  });

  it("turns the cycle on when its bars are given with cycle \"unchanged\", with or without beats, and says so", async () => {
    for (const beats of [{}, { cycle_start_beat: 2, cycle_end_beat: 3 }]) {
      const bridge = createFakeBridge({ ...emptyProject, cycleOn: false });
      const switches: boolean[] = [];
      const tool = setProjectTool(bridge, (result) => switches.push(result.project.cycleOn));

      const said = await tool.run({ ...NOTHING, cycle_start_bar: 2, cycle_end_bar: 2, cycle: "unchanged", ...beats });

      expect(said, JSON.stringify(beats)).toMatch(/; Cycle off → on\.$/);
      expect(switches, JSON.stringify(beats)).toEqual([true]);
    }
  });

  it("keeps the cycle off when its bars are given with cycle \"off\"", async () => {
    const bridge = createFakeBridge({ ...emptyProject, cycleOn: false });
    const switches: boolean[] = [];
    const tool = setProjectTool(bridge, (result) => switches.push(result.project.cycleOn));

    const said = await tool.run({ ...NOTHING, cycle_start_bar: 2, cycle_end_bar: 2, cycle: "off" });

    expect(said).not.toContain("Cycle off → on");
    expect(bridge.settingsCalls).toEqual([settingsAsked({ cycleStartBar: 2, cycleEndBar: 2, cycleOn: false })]);
    expect(switches).toEqual([false]);
  });

  it("leaves the cycle as it is with cycle \"unchanged\"", async () => {
    const bridge = createFakeBridge();
    const tool = setProjectTool(bridge, () => {});

    await tool.run({ ...NOTHING, cycle: "unchanged", tempo_bpm: 100 });

    expect(bridge.settingsCalls).toEqual([settingsAsked({ tempoBpm: 100 })]);
  });

  it("refuses a cycle that is not on, off or unchanged, and refuses \"unchanged\" alone, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = setProjectTool(bridge, () => {});

    await expect(tool.run({ ...NOTHING, cycle: "sometimes" })).rejects.toThrow(/^INVALID_INPUT: set_project needs .*cycle \("on" or "off"\)/);
    await expect(tool.run({ ...NOTHING, cycle: "unchanged" })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.settingsCalls).toEqual([]);
  });

  it("refuses a beat given with both cycle bars 0, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = setProjectTool(bridge, () => {});
    for (const beats of [{ cycle_start_beat: 3, cycle_end_beat: 0 }, { cycle_start_beat: 0, cycle_end_beat: 4 }]) {
      const asked = { ...NOTHING, cycle_start_bar: 0, cycle_end_bar: 0, tempo_bpm: 100, ...beats };
      await expect(tool.run(asked)).rejects.toThrow(/^INVALID_INPUT: set_project needs .*cycle_start_beat/);
    }
    expect(bridge.settingsCalls).toEqual([]);
  });

  it("passes on the core's refusal, and reports no change", async () => {
    const bridge = createFakeBridge();
    bridge.refuseSettings = "nothing was changed: the tempo must be 20 to 300 bpm";
    const applied: unknown[] = [];
    const tool = setProjectTool(bridge, (result) => applied.push(result));

    await expect(tool.run({ ...NOTHING, tempo_bpm: 900 })).rejects.toThrow("the tempo must be 20 to 300 bpm");
    expect(applied).toEqual([]);
  });

  it("calls the project's range the cycle, never the loop", () => {
    const words = (spec: object) => JSON.stringify(spec);
    const setProject = words(setProjectTool(createFakeBridge(), () => {}).spec);
    const readRegion = words(readRegionTool(createFakeBridge()).spec);
    expect(setProject).toContain("the bars the cycle plays");
    expect(setProject).not.toMatch(/loop/i);
    expect(readRegion).toContain("time signature and cycle");
    expect(readRegion).not.toMatch(/loop/i);
  });

  it("says that giving the cycle's bars turns the cycle on unless cycle is \"off\"", () => {
    const { properties } = setProjectTool(createFakeBridge(), () => {}).spec.inputSchema as { properties: { cycle: { description: string } } };
    expect(properties.cycle.description).toContain(`except that giving the cycle's bars (with or without its beats) turns the cycle on as well, unless this is "off".`);
  });

  it("has a schema strict tool use accepts", () => {
    const { inputSchema } = setProjectTool(createFakeBridge(), () => {}).spec;
    expect(inputSchema).toMatchObject({
      required: [
        "length_bars",
        "cycle_start_bar",
        "cycle_end_bar",
        "cycle_start_beat",
        "cycle_end_beat",
        "cycle",
        "tempo_bpm",
        "key_root",
        "key_scale",
        "master_volume",
      ],
      additionalProperties: false,
    });
  });
});

describe("the set_project tool and the master volume", () => {
  const LEFT_AS_THEY_ARE = {
    length_bars: 0,
    cycle_start_bar: 0,
    cycle_end_bar: 0,
    cycle_start_beat: 0,
    cycle_end_beat: 0,
    tempo_bpm: 0,
    key_root: "unchanged",
    key_scale: "unchanged",
    master_volume: -1,
  };

  it("turns the whole song down to 70, and the card says so", async () => {
    const bridge = createFakeBridge();
    const cards: string[][] = [];
    const tool = setProjectTool(bridge, (result) => cards.push(result.changes));

    const result = await tool.run({ ...LEFT_AS_THEY_ARE, master_volume: 70 });

    expect(bridge.settingsCalls).toEqual([settingsAsked({ masterVolume: 70 })]);
    expect(cards).toEqual([["Master volume 100% → 70%"]]);
    expect(result).toBe("Done: Master volume 100% → 70%.");
  });

  it("takes the master volume alone as asking for something", async () => {
    const bridge = createFakeBridge();

    await setProjectTool(bridge, () => {}).run({ ...LEFT_AS_THEY_ARE, master_volume: 0 });

    expect(bridge.settingsCalls).toEqual([settingsAsked({ masterVolume: 0 })]);
  });

  it("leaves the master volume as it is at -1", async () => {
    const bridge = createFakeBridge();

    await setProjectTool(bridge, () => {}).run({ ...LEFT_AS_THEY_ARE, tempo_bpm: 90 });

    expect(bridge.settingsCalls).toEqual([settingsAsked({ tempoBpm: 90 })]);
    await expect(setProjectTool(bridge, () => {}).run(LEFT_AS_THEY_ARE)).rejects.toThrow(/^INVALID_INPUT: set_project needs .*master_volume/);
  });

  it("leaves a master volume past the top to the core, which says why it is refused", async () => {
    const bridge = createFakeBridge();
    const cards: unknown[] = [];
    const PAST_THE_TOP = 120;

    await expect(setProjectTool(bridge, (result) => cards.push(result)).run({ ...LEFT_AS_THEY_ARE, master_volume: PAST_THE_TOP })).rejects.toThrow(
      "cannot make it louder",
    );
    expect(bridge.settingsCalls).toEqual([settingsAsked({ masterVolume: PAST_THE_TOP })]);
    expect(cards).toEqual([]);
  });

  it("refuses a master volume that is not a whole number from 0, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = setProjectTool(bridge, () => {});
    for (const wrong of [-2, 70.5, "70", 256]) {
      await expect(tool.run({ ...LEFT_AS_THEY_ARE, master_volume: wrong })).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.settingsCalls).toEqual([]);
  });

  it("says the master turns the whole song down, only as written or lower, never to fix one track", () => {
    const { description, inputSchema } = setProjectTool(createFakeBridge(), () => {}).spec;
    const field = (inputSchema as { properties: Record<string, { type: string; description: string }> }).properties.master_volume;

    expect(description).toContain("the master volume");
    expect(field.type).toBe("integer");
    expect(field.description).toContain("turns the whole song down: 0 (silent) to 100 (as written, the top), or -1 to leave it");
    expect(field.description).toContain("never to fix one track");
  });
});

describe("the set_project tool and the old reverb", () => {
  it("is refused when it names the reverb's size or mix, pointing to sends, and nothing changes", async () => {
    const bridge = createFakeBridge();
    const tool = setProjectTool(bridge, () => {});

    for (const field of ["reverb_size", "reverb_mix"]) {
      await expect(tool.run({ master_volume: 70, [field]: 80 })).rejects.toThrow("SAW's old shared reverb was taken out");
    }
    expect(bridge.settingsCalls).toEqual([]);
  });

  it("offers no reverb fields", () => {
    const { description, inputSchema } = setProjectTool(createFakeBridge(), () => {}).spec;
    const fields = (inputSchema as { properties: Record<string, unknown> }).properties;

    expect(description).not.toContain("reverb");
    expect(fields.reverb_size).toBeUndefined();
    expect(fields.reverb_mix).toBeUndefined();
  });
});

describe("the set_view tool and the old reverb", () => {
  it("says the Mix layout ends with Master, and names no Reverb strip or send knob", () => {
    const { inputSchema } = setViewTool(createFakeBridge(), async () => ({ done: [], selection: null })).spec;
    const fields = (inputSchema as { properties: Record<string, { description?: string }> }).properties;

    expect(fields.layout.description).toContain("channel strips with Master at the right end");
    expect(JSON.stringify(inputSchema).toLowerCase()).not.toContain("reverb");
    expect(fields.send_knobs).toBeUndefined();
  });
});

describe("the set_project tool and the key", () => {
  const NOTHING = {
    length_bars: null,
    cycle_start_bar: null,
    cycle_end_bar: null,
    tempo_bpm: null,
    key_root: "unchanged",
    key_scale: "unchanged",
  };
  const SCALES = [
    { id: "major", name: "Major" },
    { id: "minor", name: "Minor" },
    { id: "minor-pentatonic", name: "Minor pentatonic" },
  ];
  const tool = (bridge = createFakeBridge()) => ({ bridge, tool: setProjectTool(bridge, () => {}, SCALES) });

  it("puts the project in the key the model names, the root as a number from C", async () => {
    const { bridge, tool: setProject } = tool();

    await setProject.run({ ...NOTHING, key_root: "A", key_scale: "minor" });
    await setProject.run({ ...NOTHING, key_root: "F#", key_scale: "minor-pentatonic", tempo_bpm: 90 });

    expect(bridge.settingsCalls).toEqual([
      settingsAsked({ key: { root: 9, scale: "minor" } }),
      settingsAsked({ key: { root: 6, scale: "minor-pentatonic" }, tempoBpm: 90 }),
    ]);
  });

  it("takes the project out of its key when the root is \"none\" and the scale unchanged, left out or null", async () => {
    const { bridge, tool: setProject } = tool();

    await setProject.run({ ...NOTHING, key_root: "none" });
    await setProject.run({ length_bars: null, key_root: "none", key_scale: null });

    expect(bridge.settingsCalls).toEqual([settingsAsked({ clearKey: true }), settingsAsked({ clearKey: true })]);
  });

  it("leaves the key alone when both say unchanged, or are null or left out", async () => {
    const { bridge, tool: setProject } = tool();

    await setProject.run({ ...NOTHING, tempo_bpm: 100 });
    await setProject.run({ ...NOTHING, key_root: null, key_scale: null, tempo_bpm: 101 });
    await setProject.run({ tempo_bpm: 102 });

    expect(bridge.settingsCalls).toEqual([
      settingsAsked({ tempoBpm: 100 }),
      settingsAsked({ tempoBpm: 101 }),
      settingsAsked({ tempoBpm: 102 }),
    ]);
  });

  it("refuses a call that changes nothing at all", async () => {
    const { bridge, tool: setProject } = tool();

    await expect(setProject.run(NOTHING)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.settingsCalls).toEqual([]);
  });

  it("refuses a key it cannot make sense of, a flat among them since roots are written as sharps, without the core acting on it", async () => {
    const { bridge, tool: setProject } = tool();
    const bad = [
      { ...NOTHING, key_root: "A" },
      { ...NOTHING, key_root: "A", key_scale: null },
      { ...NOTHING, key_scale: "minor" },
      { ...NOTHING, key_root: "none", key_scale: "minor" },
      { ...NOTHING, key_root: "H", key_scale: "minor" },
      { ...NOTHING, key_root: "Bb", key_scale: "minor" },
      { ...NOTHING, key_root: 9, key_scale: "minor" },
    ];
    for (const input of bad) await expect(setProject.run(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.settingsCalls).toEqual([]);
  });

  it("refuses a scale there is not, naming the ones the core has", async () => {
    const { bridge, tool: setProject } = tool();

    const refusal = setProject.run({ ...NOTHING, key_root: "C", key_scale: "blues" });

    await expect(refusal).rejects.toThrow('there is no scale "blues". The scales are major, minor, dorian, phrygian, lydian, mixolydian, locrian, major-pentatonic, minor-pentatonic.');
    expect(bridge.settingsCalls).toEqual([]);
  });

  it("offers the model exactly the notes there are as plain text choices, and the scales there are by name in a plain string, never on a field that may be null", () => {
    const { properties } = setProjectTool(createFakeBridge(), () => {}, SCALES).spec.inputSchema as {
      properties: Record<string, { type: unknown; enum?: unknown[]; description?: string }>;
    };

    const notes = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    expect(properties.key_root.enum).toEqual([...notes, "none", "unchanged"]);
    expect(properties.key_scale.enum).toBeUndefined();
    expect(properties.key_scale.description).toContain("One of: major (Major), minor (Minor), minor-pentatonic (Minor pentatonic).");
    for (const field of [properties.key_root, properties.key_scale]) {
      expect(field.type).toBe("string");
      expect(field.enum ?? []).not.toContain(null);
    }
  });

  it("still takes a scale by name before the scales are known, leaving the core to judge it", async () => {
    const bridge = createFakeBridge();
    const setProject = setProjectTool(bridge, () => {});

    await setProject.run({ ...NOTHING, key_root: "D", key_scale: "dorian" });

    expect(bridge.settingsCalls).toEqual([settingsAsked({ key: { root: 2, scale: "dorian" } })]);
    const { properties } = setProject.spec.inputSchema as { properties: Record<string, { enum?: unknown[] }> };
    expect(properties.key_scale.enum).toBeUndefined();
  });
});

describe("the transform_notes tool", () => {
  const NOTHING = {
    target: "bars",
    track: "Synth",
    start_bar: 1,
    end_bar: 2,
    semitones: null,
    step: "none",
    velocity: null,
    percent: null,
    summary: "A test change.",
  };
  const SELECTED = [
    { clipId: 1, noteId: 4 },
    { clipId: 1, noteId: 7 },
  ];
  const tool = (selected = SELECTED) => {
    const bridge = createFakeBridge();
    const proposed: (number | undefined)[] = [];
    const transform = transformNotesTool(bridge, (project) => proposed.push(project.proposal?.id), () => selected);
    return { bridge, proposed, transform };
  };
  const inBars = { notes: null, track: "Synth", startBar: 1, endBar: 2, pitches: "", summary: "A test change." };

  const EIGHTH_TICKS = 480;

  it("proposes each kind of change over a range of bars, in the core's terms", async () => {
    const { bridge, transform } = tool();

    await transform.run({ ...NOTHING, operation: "transpose", semitones: 7 });
    await transform.run({ ...NOTHING, operation: "quantise", step: "1/8" });
    await transform.run({ ...NOTHING, operation: "snap_ends", step: "1/8" });
    await transform.run({ ...NOTHING, operation: "set_velocity", velocity: 64 });
    await transform.run({ ...NOTHING, operation: "scale_velocity", percent: 80 });

    expect(bridge.transformCalls).toEqual([
      { ...inBars, transform: { type: "transpose", semitones: 7 } },
      { ...inBars, transform: { type: "quantise", stepTicks: EIGHTH_TICKS } },
      { ...inBars, transform: { type: "snapEnds", stepTicks: EIGHTH_TICKS } },
      { ...inBars, transform: { type: "setVelocity", velocity: 64 } },
      { ...inBars, transform: { type: "scaleVelocity", percent: 80 } },
    ]);
  });

  it("acts on the notes that were selected when asked to", async () => {
    const { bridge, transform } = tool();

    await transform.run({ ...NOTHING, target: "selection", track: null, start_bar: null, end_bar: null, operation: "transpose", semitones: -12, summary: "A test change." });

    expect(bridge.transformCalls).toEqual([
      { notes: SELECTED, track: null, startBar: null, endBar: null, pitches: null, transform: { type: "transpose", semitones: -12 }, summary: "A test change." },
    ]);
  });

  it("aims at only the pitches or pads named in the bars, and refuses pitches with the selection", async () => {
    const { bridge, transform } = tool();

    await transform.run({ ...NOTHING, track: "Drums", pitches: "closed-hat, open-hat", operation: "change_velocity", velocity: -10 });
    const refused = await transform
      .run({ ...NOTHING, target: "selection", track: null, start_bar: null, end_bar: null, pitches: "closed-hat", operation: "change_velocity", velocity: -10 })
      .then(String, (refusal: Error) => refusal.message);

    expect(bridge.transformCalls).toEqual([
      { ...inBars, track: "Drums", pitches: "closed-hat, open-hat", transform: { type: "changeVelocity", amount: -10 } },
    ]);
    expect(refused).toMatch(/^INVALID_INPUT: transform_notes needs target/);
    expect(refused).toContain('pitches is "" unless target is "bars"');
  });

  it("offers pitches or pads to aim at, separated by commas, with \"\" for every note, and says not to select them to aim", () => {
    const { spec } = tool().transform;
    const field = (spec.inputSchema as { properties: { pitches: { type: string; description: string } } }).properties.pitches;

    expect(field.type).toBe("string");
    expect(field.description).toContain('"closed-hat, open-hat" or "G2"');
    expect(field.description).toContain('"" for every note in those bars, and "" with "selection"');
    expect(field.description).toContain("instead of selecting those notes: the user's selection is left as it is");
    expect(spec.description).toContain('"make the hats softer" is the closed-hat and open-hat hits');
  });

  it("reports the proposal to the app and the core's summary to the model", async () => {
    const { proposed, transform } = tool();

    const result = await transform.run({ ...NOTHING, operation: "transpose", semitones: 7 });

    expect(result).toBe("Proposed a transform.");
    expect(proposed).toEqual([1]);
  });

  it("refuses the selection when nothing was selected, saying to name bars", async () => {
    const { bridge, transform } = tool([]);

    const refusal = transform.run({ ...NOTHING, target: "selection", operation: "transpose", semitones: 2, summary: "A test change." });

    await expect(refusal).rejects.toThrow(/nothing is selected.*bars/i);
    expect(bridge.transformCalls).toEqual([]);
  });

  it("refuses malformed input, a step named for what every object has among it, without the core acting on it", async () => {
    const { bridge, transform } = tool();
    const bad = [
      null,
      { ...NOTHING, operation: "reverse" },
      { ...NOTHING, operation: "transpose" },
      { ...NOTHING, operation: "transpose", semitones: 1.5 },
      { ...NOTHING, operation: "transpose", semitones: 0 },
      { ...NOTHING, operation: "quantise" },
      { ...NOTHING, operation: "quantise", step: "1/3" },
      { ...NOTHING, operation: "quantise", step: "toString" },
      { ...NOTHING, operation: "snap_ends", step: "none" },
      { ...NOTHING, operation: "snap_ends", step: "1/3" },
      { ...NOTHING, operation: "transpose", semitones: 128 },
      { ...NOTHING, operation: "transpose", semitones: -1e10 },
      { ...NOTHING, operation: "scale_velocity", percent: 1e10 },
      { ...NOTHING, operation: "set_velocity" },
      { ...NOTHING, operation: "set_velocity", velocity: 0 },
      { ...NOTHING, operation: "set_velocity", velocity: 128 },
      { ...NOTHING, operation: "scale_velocity" },
      { ...NOTHING, operation: "scale_velocity", percent: 0 },
      { ...NOTHING, operation: "transpose", semitones: 2, target: "everything", summary: "A test change." },
      { ...NOTHING, operation: "transpose", semitones: 2, track: null },
      { ...NOTHING, operation: "transpose", semitones: 2, start_bar: 0 },
      { ...NOTHING, operation: "transpose", semitones: 2, end_bar: null },
    ];
    for (const input of bad) await expect(transform.run(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.transformCalls).toEqual([]);
  });

  it("says in its refusal every operation, with the fields each uses and the values they may take", async () => {
    const input = { ...NOTHING, operation: "reverse" };

    await expect(tool().transform.run(input)).rejects.toThrow(
      'INVALID_INPUT: transform_notes needs target ("selection", or "bars" with track, start_bar and end_bar, and pitches naming the ' +
        'pitches or pads to keep to, separated by commas, or "" for every pitch; pitches is "" unless target is "bars"), ' +
        "and operation with its own value: transpose with semitones (a whole number, not 0, at most 127 either way), " +
        "quantise with step (1/4, 1/8, 1/16, 1/32), swing with step and percent (step 1/8 or 1/16, percent a whole number from 50 " +
        "(straight) to 75), snap_ends with step (1/4, 1/8, 1/16, 1/32), " +
        "set_velocity with velocity (1 to 127), " +
        "scale_velocity with percent (a whole number above 0), change_velocity with velocity (a whole number, " +
        "not 0, at most 126 either way, negative for softer), move with step and count (a whole number, not " +
        "0, negative for earlier), set_length with step and count (a whole number from 1), change_length " +
        "with step and count (a whole number, not 0, negative for shorter), scale_length with percent (a " +
        "whole number above 0), or shift_pad with count (a whole number, not 0, negative for down); count is " +
        `at most 32000 either way. Got ${JSON.stringify(input)}`,
    );
  });

  it("has a row of its table for every operation its schema offers, and offers every row", () => {
    const { properties } = tool().transform.spec.inputSchema as { properties: { operation: { enum: string[] } } };

    expect(Object.keys(TRANSFORM_OPERATION_TABLE).sort()).toEqual([...properties.operation.enum].sort());
  });

  it("passes on the core's refusal, and reports no proposal", async () => {
    const { bridge, proposed, transform } = tool();
    bridge.refuseTransform = "nothing was proposed: there are no notes there to change";

    await expect(transform.run({ ...NOTHING, operation: "transpose", semitones: 2 })).rejects.toThrow("no notes there");
    expect(proposed).toEqual([]);
  });

  it("has a schema strict tool use accepts", () => {
    const { inputSchema } = tool().transform.spec;
    expect(inputSchema).toMatchObject({
      required: ["target", "track", "start_bar", "end_bar", "pitches", "operation", "semitones", "step", "count", "velocity", "percent", "summary"],
      additionalProperties: false,
    });
  });
});

describe("the change_track tool", () => {
  const call = (changed: object) => ({ operation: "add", track: null, name: null, sound: "none", ...changed });
  const tool = (bridge = createFakeBridge()) => ({ bridge, run: changeTrackTool(bridge, () => {}, SOUNDS).run });

  it("adds a track with the sound the model names, called what it says or left to be numbered", async () => {
    const { bridge, run } = tool();

    await run(call({ operation: "add", sound: "bass", name: " Low end " }));
    await run(call({ operation: "add", sound: "drums" }));

    expect(bridge.trackChanges).toEqual([
      { type: "add", name: "Low end", sound: "bass" },
      { type: "add", name: null, sound: "drums" },
    ]);
  });

  it("tells the model to name an added track after its part's role, not its sound, and of the number it gets otherwise", () => {
    const { inputSchema } = changeTrackTool(createFakeBridge(), () => {}, SOUNDS).spec;
    const said = JSON.stringify(inputSchema);

    expect(said).toContain('For add: the part\'s role (\\"Lead\\", \\"Bass\\", \\"Drums\\"), not the name of its sound');
    expect(said).toContain('numbered by its place (\\"Track 2\\")');
    expect(said).not.toContain("named for its sound");
    expect(SYSTEM_PROMPT).toContain("Name a track you add after its part's role in the music");
    expect(SYSTEM_PROMPT).toContain('not after the sound it plays: a lead melody on an electric piano is "Lead", not "Electric piano"');
  });

  it("adds an audio track with the sound \"audio\", which the model is offered among the sounds", async () => {
    const { bridge, run } = tool();

    await run(call({ operation: "add", sound: "audio" }));

    expect(bridge.trackChanges).toEqual([{ type: "add", name: null, sound: "audio" }]);
    const { inputSchema } = changeTrackTool(createFakeBridge(), () => {}, SOUNDS).spec;
    expect(JSON.stringify(inputSchema)).toContain("audio (an audio track, which holds no notes)");
  });

  it("duplicates a track, with the copy named or left to be named after the original, and never no track", async () => {
    const { bridge, run } = tool();

    await run(call({ operation: "duplicate", track: "Synth" }));
    await run(call({ operation: "duplicate", track: "Synth", name: " Synth, an octave up " }));
    await expect(run(call({ operation: "duplicate" }))).rejects.toThrow("INVALID_INPUT");

    expect(bridge.trackChanges).toEqual([
      { type: "duplicate", track: "Synth", name: null },
      { type: "duplicate", track: "Synth", name: "Synth, an octave up" },
    ]);
  });

  it("renames a track, deletes one, and changes what one plays", async () => {
    const { bridge, run } = tool();

    await run(call({ operation: "rename", track: "Synth", name: "Lead" }));
    await run(call({ operation: "set_sound", track: "Lead", sound: "epiano" }));
    await run(call({ operation: "delete", track: "Lead" }));

    expect(bridge.trackChanges).toEqual([
      { type: "rename", track: "Synth", name: "Lead" },
      { type: "setSound", track: "Lead", sound: "epiano" },
      { type: "delete", track: "Lead" },
    ]);
  });

  it("reports what the core did to the app, and its summary to the model", async () => {
    const bridge = createFakeBridge();
    const applied: string[][] = [];
    const result = await changeTrackTool(bridge, ({ changes }) => applied.push(changes), SOUNDS).run(
      call({ operation: "add", sound: "bass", name: "Bass" }),
    );

    expect(applied).toEqual([['Added the track "Bass" (Bass)']]);
    expect(result).toBe('Done: Added the track "Bass" (Bass).');
  });

  it("refuses malformed input without the core acting on it", async () => {
    const { bridge, run } = tool();
    const malformed = [
      null,
      call({ operation: "tidy" }),
      call({ operation: "add" }),
      call({ operation: "add", sound: "bass", name: 3 }),
      call({ operation: "rename", name: "Lead" }),
      call({ operation: "rename", track: "Synth" }),
      call({ operation: "delete" }),
      call({ operation: "set_sound", track: "Synth" }),
      call({ operation: "set_sound", sound: "bass" }),
    ];

    for (const input of malformed) await expect(run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.trackChanges).toEqual([]);
  });

  it("refuses a sound there is not, naming the ones there are", async () => {
    const { bridge, run } = tool();

    await expect(run(call({ operation: "add", sound: "piano" }))).rejects.toThrow(
      /there is no sound "piano"\. The sounds are synth \(Synth\), bass \(Bass\),/,
    );
    expect(bridge.trackChanges).toEqual([]);
  });

  it("passes on the core's refusal, and reports no change", async () => {
    const bridge = createFakeBridge();
    bridge.refuseTrackChange = 'nothing was changed: "Synth" is the only track, and a project keeps at least one.';
    const applied: unknown[] = [];

    await expect(
      changeTrackTool(bridge, (result) => applied.push(result), SOUNDS).run(call({ operation: "delete", track: "Synth" })),
    ).rejects.toThrow('"Synth" is the only track');
    expect(applied).toEqual([]);
  });

  it("offers the model exactly the sounds there are, as plain text choices, with every field required", () => {
    const { inputSchema } = changeTrackTool(createFakeBridge(), () => {}, SOUNDS).spec;
    const { properties, required } = inputSchema as { properties: Record<string, { type: unknown; enum?: string[] }>; required: string[] };

    expect(properties.sound).toMatchObject({ type: "string", enum: [...SOUNDS.map((sound) => sound.id), "audio", "none"] });
    expect(properties.operation.enum).toEqual([
      "add",
      "duplicate",
      "rename",
      "delete",
      "move",
      "set_sound",
      "set_glide",
      "set_pan",
      "set_curve",
      "change_point",
      "set_plugin",
      "clear_plugin",
      "add_effect",
      "remove_effect",
      "move_effect",
      "effect_off",
      "effect_on",
      "set_sound_settings",
      "set_plugin_controls",
      "add_bus",
      "rename_bus",
      "delete_bus",
      "route",
      "set_send",
      "remove_send",
    ]);
    expect(required).toEqual(["operation", "track", "name", "sound", "amount", "setting", "points", "plugin", "sound_settings", "controls"]);
    expect(inputSchema).toMatchObject({ additionalProperties: false });
  });

  it("sets a track's glide time with set_glide and amount, and every other operation gives amount 0", async () => {
    const bass = createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] });
    const { bridge, run } = tool(bass);

    const result = await run(call({ operation: "set_glide", track: "Bass", amount: 200 }));
    await run(call({ operation: "set_glide", track: "Bass", amount: 0 }));
    await run(call({ operation: "rename", track: "Synth", name: "Lead", amount: 0 }));
    await run(call({ operation: "set_sound", track: "Lead", sound: "epiano", amount: 0 }));

    expect(result).toBe('Done: The track "Bass" glides for 200 ms (it glided for 50 ms).');
    expect(bridge.trackChanges).toEqual([
      { type: "setGlide", track: "Bass", ms: 200 },
      { type: "setGlide", track: "Bass", ms: 0 },
      { type: "rename", track: "Synth", name: "Lead" },
      { type: "setSound", track: "Lead", sound: "epiano" },
    ]);
  });

  it("sets a sub bass track's glide time with set_glide, as it plays one note at a time too", async () => {
    const { bridge, run } = tool(createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth"), track(2, "Boom", { sound: "sub-bass" })] }));

    const result = await run(call({ operation: "set_glide", track: "Boom", amount: 300 }));

    expect(result).toBe('Done: The track "Boom" glides for 300 ms (it glided for 50 ms).');
    expect(bridge.trackChanges).toEqual([{ type: "setGlide", track: "Boom", ms: 300 }]);
  });

  it("refuses set_glide outside 0 to 1000 ms, or with no track, without the core acting on it", async () => {
    const { bridge, run } = tool();

    for (const amount of [1500, -1, 2.5, "200"]) {
      await expect(run(call({ operation: "set_glide", track: "Bass", amount }))).rejects.toThrow(
        "set_glide with track and amount (the glide time: a whole number of milliseconds from 0 to 1000)",
      );
    }
    await expect(run(call({ operation: "set_glide", track: "", amount: 200 }))).rejects.toThrow("INVALID_INPUT");
    expect(bridge.trackChanges).toEqual([]);
  });

  it("passes on the core's worded refusal of set_glide on a track that plays chords, a drum kit or an audio track", async () => {
    const tracks = [track(1, "Synth"), track(2, "Vocals", { sound: "audio", clips: [] }), track(3, "Drums", { sound: "drums" })];
    const { run } = tool(createFakeBridge({ ...emptyProject, tracks }));

    await expect(run(call({ operation: "set_glide", track: "Synth", amount: 200 }))).rejects.toThrow(
      '"Synth" plays Synth, which does not play one note at a time, so it has no glide time to set',
    );
    await expect(run(call({ operation: "set_glide", track: "Vocals", amount: 200 }))).rejects.toThrow(
      '"Vocals" is an audio track, so it has no glide time to set',
    );
    await expect(run(call({ operation: "set_glide", track: "Drums", amount: 200 }))).rejects.toThrow(
      '"Drums" plays Drums, which does not play one note at a time, so it has no glide time to set',
    );
  });

  it("pans a track with set_pan and amount, and the card says from where to where", async () => {
    const applied: string[][] = [];
    const bridge = createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth"), track(2, "Hats", { sound: "drums" })] });

    const result = await changeTrackTool(bridge, ({ changes }) => applied.push(changes), SOUNDS).run(
      call({ operation: "set_pan", track: "Hats", amount: -30 }),
    );

    expect(bridge.trackChanges).toEqual([{ type: "setPan", track: "Hats", pan: -30 }]);
    expect(applied).toEqual([['Panned "Hats" C → L30']]);
    expect(result).toBe('Done: Panned "Hats" C → L30.');
  });

  it("refuses set_pan past either side with the range, without the core acting on it", async () => {
    const { bridge, run } = tool();

    for (const amount of [150, -101, 2.5, "30"]) {
      await expect(run(call({ operation: "set_pan", track: "Synth", amount })), String(amount)).rejects.toThrow(
        "set_pan with track and amount (the pan: a whole number from -100, hard left, to 100, hard right, 0 at the centre)",
      );
    }
    expect(bridge.trackChanges).toEqual([]);
  });

  it("passes on the core's refusal to pan a track there is not, naming the tracks", async () => {
    const { run } = tool(createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth"), track(2, "Hats", { sound: "drums" })] }));

    await expect(run(call({ operation: "set_pan", track: "Keys", amount: -30 }))).rejects.toThrow(
      'there is no track named "Keys". The tracks are: "Synth", "Hats".',
    );
  });

  it("refuses set_send and a curve of the send, pointing to sends, without the core acting on it", async () => {
    const { bridge, run } = tool();

    await expect(run(call({ operation: "set_send", track: "Synth", amount: 25 }))).rejects.toThrow(
      "so the reverb send is gone. For reverb, put a reverb on a bus, SAW's Reverb with its Mix at 100 or a reverb plugin, and send tracks to that bus with sends.",
    );
    await expect(run(call({ operation: "set_curve", track: "Synth", setting: "send", points: [] }))).rejects.toThrow("so the reverb send's curve is gone");
    expect(bridge.trackChanges).toEqual([]);
  });

  it("says in its description that a pan keeps an open proposal open, and names no reverb", () => {
    const { description } = changeTrackTool(createFakeBridge(), () => {}, SOUNDS).spec;

    expect(description).toContain("a glide time or a pan keeps it open");
    expect(description).not.toContain("reverb");
  });

  it("still takes every other operation, set_glide included, with amount 0 where it is not used", async () => {
    const bass = createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] });
    const { bridge, run } = tool(bass);

    await run(call({ operation: "add", sound: "bass", name: "", amount: 0 }));
    await run(call({ operation: "duplicate", track: "Synth", name: "", amount: 0 }));
    await run(call({ operation: "rename", track: "Synth", name: "Lead", amount: 0 }));
    await run(call({ operation: "set_sound", track: "Lead", sound: "epiano", amount: 0 }));
    await run(call({ operation: "set_glide", track: "Bass", amount: 0 }));
    await run(call({ operation: "delete", track: "Synth copy", amount: 0 }));

    expect(bridge.trackChanges.map((change) => change.type)).toEqual(["add", "duplicate", "rename", "setSound", "setGlide", "delete"]);
  });

  it("offers amount as one whole number, used by set_glide and 0 otherwise", () => {
    const { inputSchema } = changeTrackTool(createFakeBridge(), () => {}, SOUNDS).spec;
    const { properties } = inputSchema as { properties: Record<string, { type: unknown; description: string }> };

    expect(properties.amount.type).toBe("integer");
    expect(properties.amount.description).toContain("For set_glide: the glide time in milliseconds, 0 to 1000");
    expect(properties.amount.description).toContain("For set_pan: the pan, -100 (hard left) to 100 (hard right), 0 at the centre.");
    expect(properties.amount.description).toContain("Otherwise 0.");
  });

  it("refuses a sound there is not even before the page knows the sounds, as the core always knows them", async () => {
    const bridge = createFakeBridge();
    const early = changeTrackTool(bridge, () => {});

    await expect(early.run(call({ operation: "add", sound: "theremin" }))).rejects.toThrow('there is no sound "theremin". The sounds are synth (Synth),');

    expect(bridge.trackChanges).toEqual([]);
    expect((early.spec.inputSchema as { properties: { sound: object } }).properties.sound).not.toHaveProperty("enum");
  });
});

describe("the change_clip tool", () => {
  const strictCall = (fields: object) => ({ bar: 0, name: "", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "", ...fields });
  const tool = (bridge = createFakeBridge()) => {
    const applied: string[][] = [];
    return { bridge, applied, run: changeClipTool(bridge, ({ changes }) => applied.push(changes)).run };
  };

  describe("import", () => {
    const importing = (picked: AudioPicked | null) => {
      const bridge = createFakeBridge();
      const applied: string[][] = [];
      const panelsOpened: number[] = [];
      const pickAudio = async () => {
        panelsOpened.push(1);
        return picked;
      };
      return { bridge, applied, panelsOpened, run: changeClipTool(bridge, ({ changes }) => applied.push(changes), pickAudio).run };
    };

    it("opens the file panel, then imports what the user picked onto a new audio track, with no path anywhere", async () => {
      const { bridge, applied, panelsOpened, run } = importing({ pick: 4, name: "Vox" });

      const result = await run(strictCall({ operation: "import", track: "", bar: 5 }));

      expect(panelsOpened).toEqual([1]);
      expect(bridge.clipChanges).toEqual([{ type: "import", track: null, bar: 5, pick: 4 }]);
      expect(applied).toEqual([['Imported "Vox" onto a new audio track "Audio", bar 5']]);
      expect(result).toBe('Done: Imported "Vox" onto a new audio track "Audio", bar 5.');
    });

    it("imports onto the audio track named, once the core has checked that track and bar", async () => {
      const { bridge, run } = importing({ pick: 2, name: "Vox" });

      await run(strictCall({ operation: "import", track: "Vocals", bar: 1 }));

      expect(bridge.importChecks).toEqual([{ track: "Vocals", bar: 1 }]);
      expect(bridge.clipChanges).toEqual([{ type: "import", track: "Vocals", bar: 1, pick: 2 }]);
    });

    it("opens no panel, and imports nothing, when the core refuses the track or bar", async () => {
      const { bridge, applied, panelsOpened, run } = importing({ pick: 1, name: "Vox" });
      bridge.refuseImport = 'nothing was changed: "Synth" is an instrument track, which holds notes alone; put audio on an audio track, or on a new one with track ""';

      await expect(run(strictCall({ operation: "import", track: "Synth", bar: 1 }))).rejects.toThrow('"Synth" is an instrument track');

      expect(bridge.importChecks).toEqual([{ track: "Synth", bar: 1 }]);
      expect(panelsOpened).toEqual([]);
      expect(bridge.clipChanges).toEqual([]);
      expect(applied).toEqual([]);
    });

    it("returns cancelled and changes nothing when the user picks no file", async () => {
      const { bridge, applied, panelsOpened, run } = importing(null);

      const result = await run(strictCall({ operation: "import", track: "", bar: 5 }));

      expect(result).toMatch(/^cancelled: nothing was imported and nothing changed/);
      expect(panelsOpened).toEqual([1]);
      expect(bridge.clipChanges).toEqual([]);
      expect(applied).toEqual([]);
    });

    it("while the user records, tells Claude to wait and opens no panel", async () => {
      const { bridge, applied, panelsOpened, run } = importing({ pick: 1, name: "Vox" });
      bridge.recording = true;

      await expect(run(strictCall({ operation: "import", track: "", bar: 5 }))).rejects.toThrow(CLAUDE_WAITS);

      expect(panelsOpened).toEqual([]);
      expect(bridge.clipChanges).toEqual([]);
      expect(applied).toEqual([]);
    });

    it("once the take ends, opens the panel and imports", async () => {
      const { bridge, panelsOpened, run } = importing({ pick: 1, name: "Vox" });
      bridge.recording = true;
      await expect(run(strictCall({ operation: "import", track: "", bar: 5 }))).rejects.toThrow(CLAUDE_WAITS);
      bridge.recording = false;

      await run(strictCall({ operation: "import", track: "", bar: 5 }));

      expect(panelsOpened).toEqual([1]);
      expect(bridge.clipChanges).toEqual([{ type: "import", track: null, bar: 5, pick: 1 }]);
    });

    it("opens no panel for a call the core refuses", async () => {
      const { panelsOpened, run } = importing({ pick: 1, name: "Vox" });

      await expect(run(strictCall({ operation: "import", track: "", bar: 0 }))).rejects.toThrow("change_clip needs operation");

      expect(panelsOpened).toEqual([]);
    });
  });

  it("splits the clip a track plays in a bar, taking every field as strict tool use sends it", async () => {
    const { bridge, run } = tool();

    await run(strictCall({ operation: "split", track: "Bass", bar: 9 }));

    expect(bridge.clipChanges).toEqual([{ type: "split", track: "Bass", bar: 9 }]);
  });

  it("splits an audio clip as any clip, reporting the core's card, which calls it an audio clip", async () => {
    const { bridge, applied, run } = tool();
    const line = 'Split the audio clip "Verse take" (bars 1 to 4) into bars 1 to 2 and 3 to 4';
    bridge.respondClipChange = () => ({ summary: `Done: ${line}.`, changes: [line], step: 1, project: emptyProject });

    const result = await run(strictCall({ operation: "split", track: "Vocals", bar: 3 }));

    expect(bridge.clipChanges).toEqual([{ type: "split", track: "Vocals", bar: 3 }]);
    expect(applied).toEqual([[line]]);
    expect(result).toBe(`Done: ${line}.`);
  });

  it("renames the clip a track plays in a bar, taking every field as strict tool use sends it", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "rename", track: "Bass", bar: 5, name: "Fill" }));

    expect(bridge.clipChanges).toEqual([{ type: "rename", track: "Bass", bar: 5, name: "Fill" }]);
    expect(applied).toEqual([['Renamed the clip at bar 5 of "Bass" to "Fill"']]);
    expect(result).toBe('Done: Renamed the clip at bar 5 of "Bass" to "Fill".');
  });

  it("deletes the clip a track plays in a bar, taking every field as strict tool use sends it", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "delete", track: "Drums", bar: 9 }));

    expect(bridge.clipChanges).toEqual([{ type: "delete", track: "Drums", bar: 9 }]);
    expect(applied).toEqual([['Deleted the clip at bar 9 of "Drums"']]);
    expect(result).toBe('Done: Deleted the clip at bar 9 of "Drums".');
  });

  it("moves the clip a track plays in a bar so it starts at to_bar, taking every field as strict tool use sends it", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "move", track: "Bass", bar: 2, to_bar: 9 }));

    expect(bridge.clipChanges).toEqual([{ type: "move", track: "Bass", bar: 2, toBar: 9, toTrack: null }]);
    expect(applied).toEqual([['Moved the clip at bar 2 of "Bass" to bar 9']]);
    expect(result).toBe('Done: Moved the clip at bar 2 of "Bass" to bar 9.');
  });

  it("moves the clip a track plays in a bar to another track when to_track names one", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "move", track: "Bass", bar: 5, to_bar: 5, to_track: "Lead" }));

    expect(bridge.clipChanges).toEqual([{ type: "move", track: "Bass", bar: 5, toBar: 5, toTrack: "Lead" }]);
    expect(applied).toEqual([['Moved the clip at bar 5 of "Bass" to bar 5 of "Lead"']]);
    expect(result).toBe('Done: Moved the clip at bar 5 of "Bass" to bar 5 of "Lead".');
  });

  it("duplicates the clip a track plays in a bar straight after it when to_bar is 0, taking every field as strict tool use sends it", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "duplicate", track: "Bass", bar: 2, to_bar: 0 }));

    expect(bridge.clipChanges).toEqual([{ type: "duplicate", track: "Bass", bar: 2, toBar: null, toTrack: null }]);
    expect(applied).toEqual([['Duplicated the clip at bar 2 of "Bass" straight after it']]);
    expect(result).toBe('Done: Duplicated the clip at bar 2 of "Bass" straight after it.');
  });

  it("duplicates the clip a track plays in a bar so the copy starts at to_bar", async () => {
    const { bridge, run } = tool();

    await run(strictCall({ operation: "duplicate", track: "Bass", bar: 2, to_bar: 9 }));

    expect(bridge.clipChanges).toEqual([{ type: "duplicate", track: "Bass", bar: 2, toBar: 9, toTrack: null }]);
  });

  it("copies the clip a track plays in a bar to another track when to_track names one, on the same bars when to_bar is 0", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "duplicate", track: "Bass", bar: 5, to_bar: 0, to_track: "Lead" }));

    expect(bridge.clipChanges).toEqual([{ type: "duplicate", track: "Bass", bar: 5, toBar: null, toTrack: "Lead" }]);
    expect(applied).toEqual([['Copied the clip at bar 5 of "Bass" to "Lead"']]);
    expect(result).toBe('Done: Copied the clip at bar 5 of "Bass" to "Lead".');
  });

  it("refuses a duplicate with no bar, or a to_bar that is not a whole number, without the core acting on it", async () => {
    const { bridge, run } = tool();

    for (const input of [
      { operation: "duplicate", track: "Bass", bar: 0, name: "", to_bar: 0 },
      { operation: "duplicate", track: "Bass", bar: 2, name: "", to_bar: 1.5 },
      { operation: "duplicate", track: "", bar: 2, name: "", to_bar: 0 },
    ]) {
      await expect(run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.clipChanges).toEqual([]);
  });

  it("resizes the clip a track plays in a bar to end at end_bar, taking every field as strict tool use sends it", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "resize", track: "Bass", bar: 2, start_bar: 0, end_bar: 8 }));

    expect(bridge.clipChanges).toEqual([{ type: "resize", track: "Bass", bar: 2, startBar: null, endBar: 8 }]);
    expect(applied).toEqual([['Resized the clip at bar 2 of "Bass" keeping its start and to end at bar 8']]);
    expect(result).toBe('Done: Resized the clip at bar 2 of "Bass" keeping its start and to end at bar 8.');
  });

  it("resizes with both start_bar and end_bar in one call, trimming the start and the end", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "resize", track: "Pad", bar: 2, start_bar: 3, end_bar: 6 }));

    expect(bridge.clipChanges).toEqual([{ type: "resize", track: "Pad", bar: 2, startBar: 3, endBar: 6 }]);
    expect(applied).toEqual([['Resized the clip at bar 2 of "Pad" to start at bar 3 and to end at bar 6']]);
    expect(result).toBe('Done: Resized the clip at bar 2 of "Pad" to start at bar 3 and to end at bar 6.');
  });

  it("resizes only the start when end_bar is 0", async () => {
    const { bridge, run } = tool();

    await run(strictCall({ operation: "resize", track: "Pad", bar: 1, start_bar: 3, end_bar: 0 }));

    expect(bridge.clipChanges).toEqual([{ type: "resize", track: "Pad", bar: 1, startBar: 3, endBar: null }]);
  });

  it("resizes with every field: start_bar and end_bar given, or 0 to keep that edge, left for the core to judge", async () => {
    const { bridge, run } = tool();

    await run(strictCall({ operation: "resize", track: "Bass", bar: 2, start_bar: 1, end_bar: 8 }));
    await run(strictCall({ operation: "resize", track: "Bass", bar: 2, start_bar: 1, end_bar: 0 }));
    await run(strictCall({ operation: "resize", track: "Bass", bar: 2, start_bar: 0, end_bar: 0 }));

    expect(bridge.clipChanges).toEqual([
      { type: "resize", track: "Bass", bar: 2, startBar: 1, endBar: 8 },
      { type: "resize", track: "Bass", bar: 2, startBar: 1, endBar: null },
      { type: "resize", track: "Bass", bar: 2, startBar: null, endBar: null },
    ]);
  });

  it("refuses a resize with no bar, no track, or an end_bar that is not a whole number, without the core acting on it", async () => {
    const { bridge, run } = tool();

    for (const input of [
      { operation: "resize", track: "Bass", bar: 0, name: "", to_bar: 0, start_bar: 0, end_bar: 8 },
      { operation: "resize", track: "", bar: 2, name: "", to_bar: 0, start_bar: 0, end_bar: 8 },
      { operation: "resize", track: "Bass", bar: 2, name: "", to_bar: 0, start_bar: 0, end_bar: 8.5 },
      { operation: "resize", track: "Bass", bar: 2, name: "", to_bar: 0, start_bar: -1, end_bar: 8 },
    ]) {
      await expect(run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.clipChanges).toEqual([]);
  });

  it("refuses a move to bar 0, or with no to_bar, without the core acting on it", async () => {
    const { bridge, run } = tool();

    for (const input of [
      { operation: "move", track: "Bass", bar: 2, name: "", to_bar: 0 },
      { operation: "move", track: "Bass", bar: 2, name: "" },
    ]) {
      await expect(run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.clipChanges).toEqual([]);
  });

  it("makes an empty clip on a track over start_bar to end_bar, taking every field as strict tool use sends it", async () => {
    const { bridge, applied, run } = tool();

    const result = await run(strictCall({ operation: "create", track: "Keys", name: " Bridge ", start_bar: 17, end_bar: 24 }));

    expect(bridge.clipChanges).toEqual([{ type: "create", track: "Keys", startBar: 17, endBar: 24, name: "Bridge" }]);
    expect(applied).toEqual([['Made an empty clip "Bridge" on "Keys", bars 17 to 24']]);
    expect(result).toBe('Done: Made an empty clip "Bridge" on "Keys", bars 17 to 24.');
  });

  it("makes a one-bar clip, and with an empty name leaves the naming to the core, which gives it the track's name", async () => {
    const { bridge, run } = tool();

    await run(strictCall({ operation: "create", track: "Keys", start_bar: 9, end_bar: 9 }));
    await run(strictCall({ operation: "create", track: "Keys", name: "  ", start_bar: 9, end_bar: 9 }));

    expect(bridge.clipChanges).toEqual([
      { type: "create", track: "Keys", startBar: 9, endBar: 9, name: "" },
      { type: "create", track: "Keys", startBar: 9, endBar: 9, name: "" },
    ]);
  });

  it("refuses a create that ends before it starts, starts or ends at bar 0, or has no track, without the core acting on it", async () => {
    const { bridge, run } = tool();
    const create = (fields: object) => strictCall({ operation: "create", track: "Keys", start_bar: 9, end_bar: 12, ...fields });

    for (const input of [create({ start_bar: 12, end_bar: 9 }), create({ start_bar: 0 }), create({ end_bar: 0 }), create({ track: "" })]) {
      await expect(run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.clipChanges).toEqual([]);
  });

  it("loops the clip a track plays in a bar up to end_bar, and unloops it, taking every field as strict tool use sends it", async () => {
    const { bridge, applied, run } = tool();

    const looped = await run(strictCall({ operation: "loop", track: "Drums", bar: 1, end_bar: 8 }));
    const unlooped = await run(strictCall({ operation: "unloop", track: "Drums", bar: 5 }));

    expect(bridge.clipChanges).toEqual([
      { type: "loop", track: "Drums", bar: 1, endBar: 8 },
      { type: "unloop", track: "Drums", bar: 5 },
    ]);
    expect(applied).toEqual([['Looped the clip at bar 1 of "Drums" to bar 8'], ['Unlooped the clip at bar 5 of "Drums"']]);
    expect(looped).toBe('Done: Looped the clip at bar 1 of "Drums" to bar 8.');
    expect(unlooped).toBe('Done: Unlooped the clip at bar 5 of "Drums".');
  });

  it("loops an audio clip and unloops it as any clip, passing on the core's card that calls it an audio clip", async () => {
    const { bridge, applied, run } = tool();
    const cards = ['The audio clip "Drum take" on "Loops" (bar 1) now loops to bar 8', 'The audio clip "Drum take" on "Loops" (bar 1) no longer loops'];
    bridge.respondClipChange = (change) => {
      const line = change.type === "loop" ? cards[0] : cards[1];
      return { summary: `Done: ${line}.`, changes: [line], step: 1, project: emptyProject };
    };

    const looped = await run(strictCall({ operation: "loop", track: "Loops", bar: 1, end_bar: 8 }));
    const unlooped = await run(strictCall({ operation: "unloop", track: "Loops", bar: 6 }));

    expect(bridge.clipChanges).toEqual([
      { type: "loop", track: "Loops", bar: 1, endBar: 8 },
      { type: "unloop", track: "Loops", bar: 6 },
    ]);
    expect(applied).toEqual([[cards[0]], [cards[1]]]);
    expect(looped).toBe(`Done: ${cards[0]}.`);
    expect(unlooped).toBe(`Done: ${cards[1]}.`);
  });

  it("refuses a loop with no end_bar or no bar, without the core acting on it", async () => {
    const { bridge, run } = tool();

    for (const input of [strictCall({ operation: "loop", track: "Drums", bar: 1, end_bar: 0 }), strictCall({ operation: "unloop", track: "Drums", bar: 0 })]) {
      await expect(run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.clipChanges).toEqual([]);
  });

  it("passes on the core's refusal of a loop on a bar no clip plays", async () => {
    const bridge = createFakeBridge();
    bridge.refuseClipChange = 'nothing was changed: "Drums" has no clip at bars 9 to 12. Its clips are bars 1 to 8 and 13 to 16.';

    await expect(tool(bridge).run(strictCall({ operation: "loop", track: "Drums", bar: 10, end_bar: 12 }))).rejects.toThrow("has no clip at bars 9 to 12");
  });

  it("passes on the core's refusal of an audio clip lengthened past its file, saying the bar its file ends in", async () => {
    const bridge = createFakeBridge();
    bridge.refuseClipChange = 'nothing was changed: the audio clip "Chorus take" (bars 9 to 12) on "Vocals" cannot end after bar 16, where its audio file ends';

    await expect(tool(bridge).run(strictCall({ operation: "resize", track: "Vocals", bar: 9, start_bar: 0, end_bar: 17 }))).rejects.toThrow(
      "cannot end after bar 16, where its audio file ends",
    );
    expect(bridge.clipChanges).toEqual([{ type: "resize", track: "Vocals", bar: 9, startBar: null, endBar: 17 }]);
  });

  it("passes on the core's refusal of a clip past the project's end", async () => {
    const bridge = createFakeBridge();
    bridge.refuseClipChange = "nothing was changed: the project is 16 bars long, so a clip cannot end at bar 20; end it at bar 16 or earlier";

    await expect(tool(bridge).run(strictCall({ operation: "create", track: "Keys", start_bar: 13, end_bar: 20 }))).rejects.toThrow(
      "end it at bar 16 or earlier",
    );
  });

  it("passes on the core's refusal of a move to where the clip already starts", async () => {
    const bridge = createFakeBridge();
    bridge.refuseClipChange = 'nothing was changed: the clip "Verse" on "Bass" already starts at bar 9';

    await expect(tool(bridge).run({ operation: "move", track: "Bass", bar: 10, name: "", to_bar: 9 })).rejects.toThrow(
      "already starts at bar 9",
    );
  });

  it.each([
    ["move", "an audio clip onto an instrument track", "Vocals", "Synth", 'nothing was changed: the clip "Chorus take" is audio, and "Synth" is an instrument track, which holds notes alone; put it on an audio track'],
    ["duplicate", "an audio clip onto an instrument track", "Vocals", "Synth", 'nothing was changed: the clip "Chorus take" is audio, and "Synth" is an instrument track, which holds notes alone; put it on an audio track'],
    ["move", "a clip of notes onto an audio track", "Synth", "Vocals", 'nothing was changed: the clip "Riff" holds notes, and "Vocals" is an audio track, which holds audio alone; put it on a track that plays notes'],
    ["duplicate", "a clip of notes onto an audio track", "Synth", "Vocals", 'nothing was changed: the clip "Riff" holds notes, and "Vocals" is an audio track, which holds audio alone; put it on a track that plays notes'],
  ])("passes on the core's worded refusal of a %s of %s, and reports no change", async (operation, _what, track, toTrack, refusal) => {
    const bridge = createFakeBridge();
    bridge.refuseClipChange = refusal;
    const { applied, run } = tool(bridge);

    await expect(run(strictCall({ operation, track, bar: 1, to_bar: 1, to_track: toTrack }))).rejects.toThrow(refusal);

    expect(applied).toEqual([]);
  });

  it("passes on the core's refusal of a delete in a bar no clip plays, which names the track's clips", async () => {
    const bridge = createFakeBridge();
    bridge.refuseClipChange = 'nothing was changed: "Drums" has no clip at bars 9 to 12. Its clips are bars 1 to 8 and 13 to 16.';
    const { applied, run } = tool(bridge);

    await expect(run({ operation: "delete", track: "Drums", bar: 10, name: "" })).rejects.toThrow(
      "Its clips are bars 1 to 8 and 13 to 16.",
    );
    expect(applied).toEqual([]);
  });

  it("refuses a rename to an empty or blank name without the core acting on it", async () => {
    const { bridge, run } = tool();

    for (const name of ["", "  "]) {
      await expect(run({ operation: "rename", track: "Bass", bar: 5, name }), JSON.stringify(name)).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.clipChanges).toEqual([]);
  });

  it("passes on the core's refusal of the name the clip already has", async () => {
    const bridge = createFakeBridge();
    bridge.refuseClipChange = 'nothing was changed: the clip at bars 5 to 8 of "Bass" is already named "Fill"';

    await expect(tool(bridge).run({ operation: "rename", track: "Bass", bar: 5, name: "Fill" })).rejects.toThrow('is already named "Fill"');
  });

  it("reports what the core did to the app, and its summary to the model", async () => {
    const { applied, run } = tool();

    const result = await run({ operation: "split", track: "Bass", bar: 9 });

    expect(applied).toEqual([['Split the clip on "Bass" at bar 9']]);
    expect(result).toBe('Done: Split the clip on "Bass" at bar 9.');
  });

  it("refuses malformed input without the core acting on it", async () => {
    const { bridge, run } = tool();

    for (const input of [null, { operation: "split", track: "Bass", bar: 0 }, { operation: "split", track: "", bar: 3 }]) {
      await expect(run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.clipChanges).toEqual([]);
  });

  it("passes on the core's refusal, naming the bars, and reports no change", async () => {
    const bridge = createFakeBridge();
    bridge.refuseClipChange =
      'nothing was changed: the clip "Bass" on "Bass" starts at bar 1, so it cannot be split there. Split it at a bar from 2 to 16.';
    const { applied, run } = tool(bridge);

    await expect(run({ operation: "split", track: "Bass", bar: 1 })).rejects.toThrow("Split it at a bar from 2 to 16.");
    expect(applied).toEqual([]);
  });

  it("offers ten operations, split, rename, delete, move, duplicate, resize, loop, unloop, create and import, with every field required and no field of more than one type", () => {
    const { inputSchema } = changeClipTool(createFakeBridge(), () => {}).spec;
    const { properties, required } = inputSchema as { properties: Record<string, { type: unknown; enum?: string[] }>; required: string[] };

    expect(properties.operation).toMatchObject({ type: "string", enum: ["split", "rename", "delete", "move", "duplicate", "resize", "loop", "unloop", "create", "import"] });
    expect(properties.track.type).toBe("string");
    expect(properties.bar.type).toBe("integer");
    expect(properties.name.type).toBe("string");
    expect(properties.to_bar.type).toBe("integer");
    expect(properties.start_bar.type).toBe("integer");
    expect(properties.end_bar.type).toBe("integer");
    expect(properties.to_track.type).toBe("string");
    expect(required).toEqual(["operation", "track", "bar", "name", "to_bar", "start_bar", "end_bar", "to_track"]);
    expect(inputSchema).toMatchObject({ additionalProperties: false });
  });
});

describe("the transform_notes tool moving notes, changing their length, moving hits to other pads, and changing velocity by an amount", () => {
  const call = (changed: object) => ({
    target: "bars",
    track: "Synth",
    start_bar: 1,
    end_bar: 1,
    semitones: null,
    step: "none",
    count: null,
    velocity: null,
    percent: null,
    summary: "A test change.",
    ...changed,
  });
  const SIXTEENTH_TICKS = 240;
  const QUARTER_TICKS = 960;
  const run = async (changed: object) => {
    const bridge = createFakeBridge();
    await transformNotesTool(bridge, () => {}, () => []).run(call(changed));
    return bridge.transformCalls.map((asked) => asked.transform);
  };

  it("moves notes by a count of steps of a note value, later or earlier, in the core's ticks", async () => {
    expect(await run({ operation: "move", step: "1/16", count: 2 })).toEqual([{ type: "move", ticks: 2 * SIXTEENTH_TICKS }]);
    expect(await run({ operation: "move", step: "1/4", count: -1 })).toEqual([{ type: "move", ticks: -QUARTER_TICKS }]);
  });

  it("gives notes a length that is a count of steps, a share of their own, or their own changed by an amount, as dragging a note's end does", async () => {
    expect(await run({ operation: "set_length", step: "1/4", count: 4 })).toEqual([{ type: "setLength", ticks: 4 * QUARTER_TICKS }]);
    expect(await run({ operation: "scale_length", percent: 50 })).toEqual([{ type: "scaleLength", percent: 50 }]);
    expect(await run({ operation: "change_length", step: "1/16", count: -1 })).toEqual([
      { type: "changeLength", ticks: -SIXTEENTH_TICKS },
    ]);
  });

  it("refuses a move or a length it cannot make sense of, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = transformNotesTool(bridge, () => {}, () => []);
    const malformed = [
      call({ operation: "move", count: 2 }),
      call({ operation: "move", step: "1/16" }),
      call({ operation: "move", step: "1/16", count: 0 }),
      call({ operation: "move", step: "1/16", count: 1.5 }),
      call({ operation: "set_length", step: "1/4", count: 0 }),
      call({ operation: "set_length", step: "1/4", count: -2 }),
      call({ operation: "scale_length", percent: 0 }),
      call({ operation: "change_length", step: "1/16", count: 0 }),
      call({ operation: "move", step: "1/32", count: 32_001 }),
    ];

    for (const input of malformed) await expect(tool.run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.transformCalls).toEqual([]);
  });

  it("moves drum hits a count of pads up the kit or, negative, down", async () => {
    expect(await run({ operation: "shift_pad", count: 1 })).toEqual([{ type: "shiftPad", pads: 1 }]);
    expect(await run({ operation: "shift_pad", count: -2 })).toEqual([{ type: "shiftPad", pads: -2 }]);
  });

  it("refuses a shift of no pads, or of a count it cannot make sense of, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = transformNotesTool(bridge, () => {}, () => []);
    const malformed = [
      call({ operation: "shift_pad", count: 0 }),
      call({ operation: "shift_pad" }),
      call({ operation: "shift_pad", count: 0.5 }),
      call({ operation: "shift_pad", count: -32_001 }),
    ];

    for (const input of malformed) await expect(tool.run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.transformCalls).toEqual([]);
  });

  it("makes notes harder or, negative, softer by an amount given in velocity", async () => {
    expect(await run({ operation: "change_velocity", velocity: 10 })).toEqual([{ type: "changeVelocity", amount: 10 }]);
    expect(await run({ operation: "change_velocity", velocity: -126 })).toEqual([{ type: "changeVelocity", amount: -126 }]);
  });

  it("refuses a change of velocity of nothing, of more than 126 either way, or not whole, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = transformNotesTool(bridge, () => {}, () => []);
    const malformed = [
      call({ operation: "change_velocity", velocity: 0 }),
      call({ operation: "change_velocity", velocity: 127 }),
      call({ operation: "change_velocity", velocity: -127 }),
      call({ operation: "change_velocity", velocity: 2.5 }),
      call({ operation: "change_velocity" }),
    ];

    for (const input of malformed) await expect(tool.run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.transformCalls).toEqual([]);
  });

  it("says what its velocity field is for each velocity operation that uses it", () => {
    const { properties } = transformNotesTool(createFakeBridge(), () => {}, () => []).spec.inputSchema as {
      properties: { operation: { description: string }; velocity: { description: string } };
    };

    expect(properties.velocity.description).toMatch(/For set_velocity: 1 \(softest\) to 127 \(hardest\)/);
    expect(properties.velocity.description).toMatch(/For change_velocity: how much harder or, negative, softer[^.]*not 0[^.]*126 either way/);
    expect(properties.operation.description).toMatch(/change_velocity: [^.]*keeping their differences[^.]*1 or 127/);
  });

  it("says what snap_ends does with step, beside quantise", () => {
    const { properties } = transformNotesTool(createFakeBridge(), () => {}, () => []).spec.inputSchema as {
      properties: { operation: { description: string }; step: { description: string } };
    };

    expect(properties.operation.description).toMatch(/quantise: move every start to the nearest step[^.]*lengths/);
    expect(properties.operation.description).toMatch(/snap_ends: move every end to the nearest step, keeping every start[^.]*first step after/);
    expect(properties.operation.description).toMatch(/four length operations are refused on a drum kit's track/);
    expect(properties.step.description).toMatch(/For quantise and snap_ends: the step to snap to/);
  });

  it("says on transpose that a kit's hits move to other pads with shift_pad", () => {
    const { properties } = transformNotesTool(createFakeBridge(), () => {}, () => []).spec.inputSchema as {
      properties: { operation: { description: string }; count: { description: string } };
    };

    expect(properties.operation.description).toMatch(/transpose: [^.]*refused on a drum kit's track[^.]*use shift_pad/);
    expect(properties.count.description).toMatch(/For shift_pad: how many pads up/);
  });
});

describe("every tool the model is offered", () => {
  const tools = claudeTools({
    bridge: createFakeBridge(),
    scales: [{ id: "major", name: "Major" }],
    sounds: SOUNDS,
    proposals: NO_PROPOSALS,
    asked: () => [],
    gridTicks: () => 240,
    onProposed: () => {},
    onApplied: () => {},
    onMixed: () => {},
    onView: async () => ({ done: [], selection: null }),
    pickAudio: async () => null,
    onSelected: () => {},
    onBroughtBack: () => {},
    onPicked: () => {},
    onLyrics: () => {},
    lyricsKept: () => [],
    onMakeLyricsCurrent: () => {},
    askTheUser: async () => "",
    onChecklist: () => {},
    lookAtWindow: async () => ({ mediaType: "image/png", data: "V0lORE9X" }),
    exportTrack: async () => null,
    onExported: () => {},
    onFindings: () => {},
    stressSource: () => ({ name: "none", stressesOf: async () => new Map() }),
    onStressChecked: () => {},
    projectNow: () => null,
    onLensSet: () => {},
    onMarked: () => {},
    setTheTone: async () => "",
  });

  it("ends with the tool for proposals set aside", () => {
    expect(tools.at(-1)?.spec.name).toBe("set_aside_proposals");
  });

  it.each(tools.map((tool) => tool.spec.name))("%s has a row in the table that words each step in the step list", (name) => {
    expect(isChatToolName(name)).toBe(true);
  });

  it.each(tools.map((tool) => [tool.spec.name, tool.spec.inputSchema] as const))(
    "%s lists choices only for fields of one plain type",
    (_name, schema) => {
      const { properties } = schema as { properties: Record<string, { type: unknown; enum?: unknown[] }> };
      for (const [field, declared] of Object.entries(properties)) {
        if (!declared.enum) continue;
        expect(typeof declared.type, `${field}: its type`).toBe("string");
        for (const choice of declared.enum) expect(typeof choice, `${field}: choice ${String(choice)}`).toBe(declared.type);
        expect(new Set(declared.enum).size, `${field}: no choice twice`).toBe(declared.enum.length);
      }
    },
  );

  it("never declares a field as a type or null", () => {
    for (const tool of tools) {
      const { properties } = tool.spec.inputSchema as { properties: Record<string, { type: unknown; anyOf?: unknown }> };
      for (const [field, declared] of Object.entries(properties)) {
        expect(typeof declared.type, `${tool.spec.name}.${field}`).toBe("string");
        expect(declared.anyOf, `${tool.spec.name}.${field}`).toBeUndefined();
      }
    }
  });
});

describe("the copy_bars tool when asked to extend", () => {
  it("joins the proposal left open by an earlier question, or none when it is not asked to", async () => {
    const OPEN_FROM_BEFORE = 7;
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {}, { answering: () => null, open: () => OPEN_FROM_BEFORE });
    const input = { track: "Synth", every_track: false, from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 1, variation: "busy", on_top: false, summary: "A test change." };

    await tool.run({ ...input, extend: true });
    await tool.run({ ...input, extend: false });

    expect(bridge.copyCalls.map((copy) => [copy.variation, copy.into])).toEqual([
      ["busy", OPEN_FROM_BEFORE],
      ["busy", null],
    ]);
  });
});

describe("the copy_bars tool", () => {
  it("says a copy into bars with no clip makes a clip over them on each track copied when accepted", () => {
    const { description } = copyBarsTool(createFakeBridge(), () => {}).spec;

    expect(description).toContain(
      "Where a track copied has no clip in the bars copied to, accepting makes one clip over each stretch of them that has none",
    );
  });

  const INPUT = {
    track: "Synth",
    every_track: false,
    from_start_bar: 1,
    from_end_bar: 4,
    to_start_bar: 5,
    to_beat: 0,
    times: 3,
    variation: "",
    extend: false,
    on_top: false,
    summary: "A test change.",
  };

  it("asks the core for the copy and joins the proposal this answer has started", async () => {
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {}, { answering: () => 1, open: () => null });

    await tool.run(INPUT);
    await tool.run({ ...INPUT, track: "", every_track: true, on_top: true, to_beat: 3 });

    expect(bridge.copyCalls).toEqual([
      { track: "Synth", toTrack: null, fromStartBar: 1, fromEndBar: 4, toStartBar: 5, toBeat: 0, times: 3, variation: null, into: 1, summary: "A test change.", onTop: false },
      { track: null, toTrack: null, fromStartBar: 1, fromEndBar: 4, toStartBar: 5, toBeat: 3, times: 3, variation: null, into: 1, summary: "A test change.", onTop: true },
    ]);
  });

  it("refuses a negative or fractional to_beat, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {});

    for (const bad of [{ ...INPUT, to_beat: -1 }, { ...INPUT, to_beat: 2.5 }, { ...INPUT, to_beat: "3" }]) {
      await expect(tool.run(bad)).rejects.toThrow("and to_beat (the beat of to_start_bar the first copy starts on");
    }
    expect(bridge.copyCalls).toEqual([]);
  });

  it("is offered to_beat as an integer, with an example of a copy that starts part-way through a bar", () => {
    const { inputSchema } = copyBarsTool(createFakeBridge(), () => {}).spec;
    const schema = inputSchema as { properties: Record<string, { type: string; description: string }>; required: string[] };

    expect(schema.properties.to_beat.type).toBe("integer");
    expect(schema.required).toContain("to_beat");
    expect(schema.properties.to_beat.description).toContain('"Copy bar 4 to start on beat 3 of bar 8" is to_start_bar 8, to_beat 3');
    expect(SYSTEM_PROMPT).toContain('"copy bar 4 to start on beat 3 of bar 8" is to_start_bar 8 with to_beat 3');
  });

  it("refuses on_top left out or not true or false, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {});
    const { on_top: _leftOut, ...withoutOnTop } = INPUT;

    for (const bad of [withoutOnTop, { ...INPUT, on_top: null }, { ...INPUT, on_top: "yes" }, { ...INPUT, on_top: 1 }]) {
      await expect(tool.run(bad)).rejects.toThrow("on_top (true or false) and to_beat");
    }
    expect(bridge.copyCalls).toEqual([]);
  });

  it("tells the model that over, layer or add means a copy on top, and is offered on_top as a boolean", () => {
    const { description, inputSchema } = copyBarsTool(createFakeBridge(), () => {}).spec;
    const schema = inputSchema as { properties: Record<string, unknown>; required: string[] };

    expect(schema.properties.on_top).toMatchObject({ type: "boolean" });
    expect(schema.required).toContain("on_top");
    expect(description).toContain("with on_top true added on top of it, which stays");
    expect(SYSTEM_PROMPT).toContain('when the user asks to put something "over" what is there, to "layer" it or to "add" it, copy on top');
    expect(SYSTEM_PROMPT).toContain("with every track on top, a track silent in the bars copied clears nothing and is left as it is");
  });

  it("refuses malformed input without the core acting on it, and passes on the core's refusal", async () => {
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {});
    const malformed = [
      null,
      { ...INPUT, times: 0 },
      { ...INPUT, times: 1.5 },
      { ...INPUT, to_start_bar: 0 },
      { ...INPUT, track: "" },
      { ...INPUT, every_track: true },
      { ...INPUT, every_track: "yes" },
    ];
    for (const bad of malformed) {
      await expect(tool.run(bad)).rejects.toThrow("INVALID_INPUT");
    }
    expect(bridge.copyCalls).toEqual([]);

    await expect(tool.run({ ...INPUT, times: 1_000 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ ...INPUT, variation: 2 })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.copyCalls).toEqual([]);

    bridge.refuseCopy = "nothing was copied: the copies would land on the bars being copied";
    await expect(tool.run(INPUT)).rejects.toThrow("would land on the bars being copied");
  });

  const SELECTION = { ...INPUT, source: "selection", track: "", from_start_bar: 0, from_end_bar: 0, to_start_bar: 6, on_top: true };
  const SELECTED = [
    { clipId: 1, noteId: 2 },
    { clipId: 1, noteId: 3 },
  ];
  const withTheSelection = (selected: readonly NoteRef[]) => ({ selected: () => selected, gridTicks: () => 240 });

  it("copies the selection with the Grid step the user has now, joining the proposal this answer has started", async () => {
    const note = (noteId: number, startTick: number) => ({ clipId: 1, noteId, trackId: 1, pitch: 60, startTick, durationTicks: 240, velocity: 100, lyric: "" });
    const bridge = createFakeBridge({ ...emptyProject, notes: [note(2, 3_900), note(3, 4_140)] });
    const tool = copyBarsTool(bridge, () => {}, { answering: () => 1, open: () => null }, withTheSelection(SELECTED));

    await tool.run({ ...SELECTION, to_beat: 3 });

    expect(bridge.copyNotesCalls).toEqual([
      { notes: SELECTED, gridTicks: 240, track: null, toTrack: null, toStartBar: 6, toBeat: 3, times: 3, variation: null, into: 1, summary: "A test change." },
    ]);
    expect(bridge.copyCalls).toEqual([]);
  });

  it("refuses to copy the selection when nothing is selected, suggesting bars, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {}, NO_PROPOSALS, withTheSelection([]));

    await expect(tool.run(SELECTION)).rejects.toThrow('nothing is selected, so there is no selection to copy. Copy bars instead: source "bars"');
    expect(bridge.copyNotesCalls).toEqual([]);
  });

  it("refuses bars, every_track true or on_top false given with the selection, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {}, NO_PROPOSALS, withTheSelection(SELECTED));

    await expect(tool.run({ ...SELECTION, from_start_bar: 1, from_end_bar: 4 })).rejects.toThrow("copies the notes selected, not bars");
    await expect(tool.run({ ...SELECTION, every_track: true })).rejects.toThrow("copies the notes selected on their one track");
    await expect(tool.run({ ...SELECTION, on_top: false })).rejects.toThrow("clear those bars with write_notes in the same proposal first");
    expect(bridge.copyNotesCalls).toEqual([]);
  });

  it("copies the selection onto the track to_track names, placed as on its own track, straight after it at to_start_bar 0", async () => {
    const note = (noteId: number, startTick: number) => ({ clipId: 1, noteId, trackId: 1, pitch: 60, startTick, durationTicks: 960, velocity: 100, lyric: "" });
    const bridge = createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth"), track(2, "Toms")], notes: [note(2, 0), note(3, 120)] });
    const tool = copyBarsTool(bridge, () => {}, NO_PROPOSALS, { selected: () => SELECTED, gridTicks: () => 480 });

    await tool.run({ ...SELECTION, to_track: " Toms ", to_start_bar: 0, to_beat: 0, times: 1 });

    expect(bridge.copyNotesCalls.map(({ toTrack, toStartBar }) => ({ toTrack, toStartBar }))).toEqual([{ toTrack: "Toms", toStartBar: 0 }]);
    const parts = bridge.openProposal?.parts.map((part) => ({ trackId: part.trackId, starts: part.added.map((copied) => copied.startTick) }));
    expect(parts).toEqual([{ trackId: 2, starts: [1_440, 1_560] }]);
  });

  it("duplicates the selection straight after itself at to_start_bar 0, spaced by its length rounded up to the Grid", async () => {
    const note = (noteId: number, startTick: number) => ({ clipId: 1, noteId, trackId: 1, pitch: 60, startTick, durationTicks: 960, velocity: 100, lyric: "" });
    const bridge = createFakeBridge({ ...emptyProject, notes: [note(2, 0), note(3, 120)] });
    const tool = copyBarsTool(bridge, () => {}, NO_PROPOSALS, { selected: () => SELECTED, gridTicks: () => 480 });

    await tool.run({ ...SELECTION, to_start_bar: 0, to_beat: 0, times: 2 });

    expect(bridge.copyNotesCalls.map(({ toStartBar, toBeat }) => ({ toStartBar, toBeat }))).toEqual([{ toStartBar: 0, toBeat: 0 }]);
    const added = bridge.openProposal?.parts.flatMap((part) => part.added.map((copied) => copied.startTick));
    expect(added).toEqual([1_440, 1_560, 2_880, 3_000]);
  });

  it("refuses to_start_bar 0 with source \"bars\", and with a to_beat for the selection, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {}, NO_PROPOSALS, withTheSelection(SELECTED));

    await expect(tool.run({ ...INPUT, to_start_bar: 0 })).rejects.toThrow("copy_bars needs track");
    await expect(tool.run({ ...SELECTION, to_start_bar: 0, to_beat: 3 })).rejects.toThrow(
      'copy_bars with source "selection" and to_start_bar 0 puts the copy straight after the selection, so to_beat is 0.',
    );
    expect(bridge.copyCalls).toEqual([]);
    expect(bridge.copyNotesCalls).toEqual([]);
  });

  it("says 0 for to_start_bar is straight after the selection, and the prompt says a duplicate with no place goes there", () => {
    const { inputSchema } = copyBarsTool(createFakeBridge(), () => {}).spec;
    const schema = inputSchema as { properties: Record<string, { description: string }> };

    expect(schema.properties.to_start_bar.description).toContain('0 with source "selection" and to_beat 0 for straight after the selection');
    expect(SYSTEM_PROMPT).toContain('to "duplicate" the selection with no place given, give to_start_bar 0 and to_beat 0');
  });

  it("is offered source as bars or the selection, and the prompt says Claude copies a selection but selects only when asked", () => {
    const { inputSchema } = copyBarsTool(createFakeBridge(), () => {}).spec;
    const schema = inputSchema as { properties: Record<string, { enum?: string[]; description: string }>; required: string[] };

    expect(schema.properties.source.enum).toEqual(["bars", "selection"]);
    expect(schema.required).toContain("source");
    expect(schema.properties.source.description).toContain("placed as paste places them");
    expect(SYSTEM_PROMPT).toContain('copy_bars with source "selection"');
    expect(SYSTEM_PROMPT).toContain("select notes only when the user asks you to select them");
  });

  it("passes the track the copies go on to the core, and the same track as none", async () => {
    const bridge = createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] });
    const tool = copyBarsTool(bridge, () => {});

    await tool.run({ ...INPUT, track: "Bass", to_track: "Synth", to_start_bar: 1, times: 1 });
    await tool.run({ ...INPUT, to_track: "" });

    expect(bridge.copyCalls.map((copy) => [copy.track, copy.toTrack, copy.fromStartBar, copy.toStartBar])).toEqual([
      ["Bass", "Synth", 1, 1],
      ["Synth", null, 1, 5],
    ]);
  });

  it("refuses to_track with every_track true, without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = copyBarsTool(bridge, () => {});

    await expect(tool.run({ ...INPUT, track: "", every_track: true, to_track: "Synth" })).rejects.toThrow(
      'copy_bars with every_track true copies each track onto itself, so to_track is "".',
    );
    expect(bridge.copyCalls).toEqual([]);
  });

  it("is offered to_track as text, with the example, and the prompt says a kit and a pitched track do not copy to each other", () => {
    const { inputSchema } = copyBarsTool(createFakeBridge(), () => {}).spec;
    const schema = inputSchema as { properties: Record<string, { type: string; description: string }>; required: string[] };

    expect(schema.properties.to_track.type).toBe("string");
    expect(schema.required).toContain("to_track");
    expect(schema.properties.to_track.description).toContain('"Put the bass line on the synth too" is track "Bass", to_track "Synth"');
    expect(SYSTEM_PROMPT).toContain('"copy the chords to the strings at bar 9" is to_track "Strings" with to_start_bar 9');
    expect(SYSTEM_PROMPT).toContain("A drum kit and a pitched track cannot copy to each other");
  });
});

describe("the mix_track tool", () => {
  const call = (changed: object) => ({ track: "Bass", muted: null, soloed: null, volume: null, ...changed });
  const HALF = 50;

  it("says whether it is an undo step is the switch in Settings, told in the user's message", () => {
    const { description } = mixTrackTool(createFakeBridge(), () => {}, () => {}).spec;

    expect(description).toContain("Whether it is an undo step the user sets in SAW's Settings (Undo Claude's Mix Changes)");
    expect(description).toContain("the user's message says which way it is set");
    expect(description).not.toContain("unlike your other changes, it is not an undo step");
  });

  it("sets what the model names and leaves the rest, and reports the project and the core's summary", async () => {
    const bridge = createFakeBridge();
    const seen: boolean[] = [];
    const tool = mixTrackTool(bridge, (project) => seen.push(project.unsaved), () => {});

    const result = await tool.run(call({ muted: true, volume: HALF }));
    await tool.run(call({ soloed: false }));

    expect(bridge.mixCalls).toEqual([
      { track: "Bass", muted: true, soloed: null, volumePercent: HALF },
      { track: "Bass", muted: null, soloed: false, volumePercent: null },
    ]);
    expect(result).toBe('Done: "Bass" set.');
    expect(seen).toEqual([true, true]);
  });

  it("refuses malformed input without the core acting on it", async () => {
    const bridge = createFakeBridge();
    const tool = mixTrackTool(bridge, () => {}, () => {});
    const malformed = [
      null,
      call({}),
      call({ track: " ", muted: true }),
      call({ muted: "yes" }),
      call({ soloed: 1 }),
      call({ volume: 300 }),
      call({ volume: -1 }),
      call({ volume: 49.5 }),
    ];

    for (const input of malformed) await expect(tool.run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.mixCalls).toEqual([]);
  });

  it("passes on the core's refusal, and reports no change", async () => {
    const bridge = createFakeBridge();
    bridge.refuseMix = 'nothing was changed: there is no track named "Bass". The tracks are: "Synth".';
    const seen: unknown[] = [];

    await expect(mixTrackTool(bridge, (project) => seen.push(project), () => {}).run(call({ muted: true }))).rejects.toThrow(
      'there is no track named "Bass"',
    );
    expect(seen).toEqual([]);
  });

  it("leaves a volume past the top of the fader to the core, which says what to do about one", async () => {
    const bridge = createFakeBridge();
    bridge.refuseMix = "nothing was changed: a track's volume is from 0 (silent) to 100. A track cannot be made louder than written: turn the others down.";
    const PAST_THE_TOP = 120;

    await expect(mixTrackTool(bridge, () => {}, () => {}).run(call({ volume: PAST_THE_TOP }))).rejects.toThrow("turn the others down");
    expect(bridge.mixCalls).toEqual([{ track: "Bass", muted: null, soloed: null, volumePercent: PAST_THE_TOP }]);
  });

  it("has a schema strict tool use accepts", () => {
    const { inputSchema } = mixTrackTool(createFakeBridge(), () => {}, () => {}).spec;
    expect(inputSchema).toMatchObject({ required: ["track", "muted", "soloed", "volume"], additionalProperties: false });
  });
});

describe("the set_view tool", () => {
  const call = (changed: object) => ({
    track: null,
    grid: "unchanged",
    show_start_bar: null,
    show_end_bar: null,
    select: "unchanged",
    select_start_bar: null,
    select_end_bar: null,
    ...changed,
  });
  const EIGHTH_TICKS = 480;
  const recording = (selection: Selected | null = null) => {
    const asked: ViewChange[] = [];
    const onView = async (change: ViewChange) => {
      asked.push(change);
      return { done: ["The editor shows the track \"Bass\""], selection };
    };
    return { asked, onView };
  };

  it("asks the app for what the model names and leaves the rest as it is", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    const result = await tool.run(call({ track: "Bass", grid: "1/8" }));
    await tool.run(call({ show_start_bar: 5, show_end_bar: 8 }));
    await tool.run(call({ select: "bars", select_start_bar: 1, select_end_bar: 2 }));
    await tool.run(call({ select: "none" }));

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, track: "Bass", gridTicks: EIGHTH_TICKS },
      { ...NO_VIEW_CHANGE, bars: { startBar: 5, endBar: 8 } },
      { ...NO_VIEW_CHANGE, select: { startBar: 1, endBar: 2, startBeat: null, endBeat: null, pitches: "", how: "replace" } },
      { ...NO_VIEW_CHANGE, select: "none" },
    ]);
    expect(result).toContain('Done: The editor shows the track "Bass".');
    expect(result).toContain("the music has not changed");
  });

  it("tells the chat the selection when it set one, and not when it did not", async () => {
    const picked = { notes: [{ clipId: 1, noteId: 2 }] };
    const seen: unknown[] = [];
    await setViewTool(createFakeBridge(), recording(picked).onView, (selection) => seen.push(selection)).run(
      call({ select: "bars", select_start_bar: 1, select_end_bar: 1 }),
    );
    await setViewTool(createFakeBridge(), recording(null).onView, (selection) => seen.push(selection)).run(call({ track: "Bass" }));

    expect(seen).toEqual([picked]);
  });

  it("takes every field as strict tool use sends it, selecting the clip in a bar with the rest left as stated", async () => {
    const { asked, onView } = recording();
    const LEAVE_THE_TRACK = "";
    const NO_BAR = 0;

    await setViewTool(createFakeBridge(), onView).run({
      track: LEAVE_THE_TRACK,
      grid: "unchanged",
      show_start_bar: NO_BAR,
      show_end_bar: NO_BAR,
      select: "clip",
      select_start_bar: 3,
      select_end_bar: NO_BAR,
    });
    await setViewTool(createFakeBridge(), onView).run({
      track: "Bass",
      grid: "1/8",
      show_start_bar: 1,
      show_end_bar: 4,
      select: "clip",
      select_start_bar: 2,
      select_end_bar: NO_BAR,
    });

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, select: { clipAtBar: 3 } },
      { ...NO_VIEW_CHANGE, track: "Bass", gridTicks: EIGHTH_TICKS, bars: { startBar: 1, endBar: 4 }, select: { clipAtBar: 2 } },
    ]);
  });

  it("offers clips to select, and says to select only when asked", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const select = (spec.inputSchema as { properties: { select: { enum: string[]; description: string } } }).properties.select;

    expect(select.enum).toEqual(["unchanged", "none", "bars", "clip", "notes"]);
    expect(select.description).toContain("any bar it plays in");
    expect(spec.description).toContain("Select a clip or notes only when the user asks");
  });

  it("offers named notes to select, one per line as read_region lists them, with \"\" when not in use", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const field = (spec.inputSchema as { properties: { select_notes: { type: string; description: string } } }).properties.select_notes;

    expect(field.type).toBe("string");
    expect(field.description).toContain('"3.2.240 C5", "5.1.000 snare"');
    expect(field.description).toContain('Otherwise "".');
    expect(spec.inputSchema.required).toContain("select_notes");
  });

  it("asks the app for the notes named, and refuses select \"notes\" naming none, or select_notes with any other select", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ select: "notes", select_notes: "3.2.240 C5", select_start_bar: 0, select_end_bar: 0 }));
    const refusals = await Promise.all(
      [
        call({ select: "notes", select_notes: "" }),
        call({ select: "bars", select_start_bar: 1, select_end_bar: 1, select_notes: "3.2.240 C5" }),
        call({ select: "unchanged", select_notes: "3.2.240 C5" }),
      ].map((input) => tool.run(input).then(String, (refusal: Error) => refusal.message)),
    );

    expect(asked).toEqual([{ ...NO_VIEW_CHANGE, select: { namedNotes: "3.2.240 C5", how: "replace" } }]);
    for (const refusal of refusals) expect(refusal).toMatch(/INVALID_INPUT: set_view takes at least one of track/);
  });

  it("offers pitches or pads to select in bars, separated by commas, with \"\" for every pitch, and says to select only some when asked", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const field = (spec.inputSchema as { properties: { select_pitches: { type: string; description: string } } }).properties.select_pitches;

    expect(field.type).toBe("string");
    expect(field.description).toContain('"closed-hat, open-hat"');
    expect(field.description).toContain('"" for every pitch');
    expect(spec.inputSchema.required).toContain("select_pitches");
    expect(spec.description).toContain("select only the hats in bars 1 to 4");
  });

  it("asks the app for only the pitches named in the bars, and refuses select_pitches with select \"none\"", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ select: "bars", select_start_bar: 1, select_end_bar: 4, select_pitches: "closed-hat, open-hat" }));
    const refused = await tool.run(call({ select: "none", select_pitches: "closed-hat" })).then(String, (refusal: Error) => refusal.message);

    expect(asked).toEqual([{ ...NO_VIEW_CHANGE, select: { startBar: 1, endBar: 4, startBeat: null, endBeat: null, pitches: "closed-hat, open-hat", how: "replace" } }]);
    expect(refused).toMatch(/INVALID_INPUT: set_view takes at least one of track/);
  });

  it("offers adding to the selection or taking out of it, with \"replace\" when not in use, and gives the whole selection afterwards", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const field = (spec.inputSchema as { properties: { select_how: { type: string; enum: string[]; description: string } } }).properties.select_how;

    expect(field.type).toBe("string");
    expect(field.enum).toEqual(["replace", "add", "remove"]);
    expect(field.description).toContain("only on the track showing");
    expect(field.description).toContain("gives the whole selection afterwards");
    expect(field.description).toContain('Otherwise "replace".');
    expect(spec.inputSchema.required).toContain("select_how");
  });

  it("asks the app to add notes named or in bars, and refuses select_how other than \"replace\" with select \"none\" or \"clip\"", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ select: "notes", select_notes: "2.1.000 C4", select_how: "add" }));
    await tool.run(call({ select: "bars", select_start_bar: 2, select_end_bar: 2, select_how: "remove" }));
    const refusals = await Promise.all(
      [
        call({ select: "none", select_how: "add" }),
        call({ select: "clip", select_start_bar: 1, select_how: "remove" }),
        call({ select: "unchanged", grid: "1/8", select_how: "add" }),
      ].map((input) => tool.run(input).then(String, (refusal: Error) => refusal.message)),
    );

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, select: { namedNotes: "2.1.000 C4", how: "add" } },
      { ...NO_VIEW_CHANGE, select: { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: "", how: "remove" } },
    ]);
    for (const refusal of refusals) expect(refusal).toMatch(/INVALID_INPUT: set_view takes at least one of track.*select_how is "replace"/);
  });

  it("offers the first and last beat of a selection in bars, whole numbers with 0 for the whole bar, and says to select part of a bar when asked", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const { properties, required } = spec.inputSchema as { properties: Record<string, { type: string; description: string }>; required: string[] };

    expect(properties.select_start_beat.type).toBe("integer");
    expect(properties.select_end_beat.type).toBe("integer");
    expect(properties.select_start_beat.description).toContain("0 to start at the bar line");
    expect(properties.select_end_beat.description).toContain("0 for the whole bar");
    expect(required).toEqual(expect.arrayContaining(["select_start_beat", "select_end_beat"]));
    expect(spec.description).toContain("select the last beat of bar 4");
  });

  it("asks the app for the beats of the bars, and refuses a beat field with select \"none\"", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ select: "bars", select_start_bar: 4, select_end_bar: 4, select_start_beat: 4, select_end_beat: 4 }));
    await tool.run(call({ select: "bars", select_start_bar: 7, select_end_bar: 8, select_start_beat: 3, select_end_beat: 0 }));
    const refusals = await Promise.all(
      [{ select: "none", select_start_beat: 4 }, { select: "none", select_end_beat: 4 }].map((fields) =>
        tool.run(call(fields)).then(String, (refusal: Error) => refusal.message),
      ),
    );

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, select: { startBar: 4, endBar: 4, startBeat: 4, endBeat: 4, pitches: "", how: "replace" } },
      { ...NO_VIEW_CHANGE, select: { startBar: 7, endBar: 8, startBeat: 3, endBeat: null, pitches: "", how: "replace" } },
    ]);
    refusals.forEach((refused) => expect(refused).toMatch(/INVALID_INPUT: set_view takes at least one of track/));
  });

  it("asks for what R records, keys or voice, alone or beside another change", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ record_input: "voice" }));
    await tool.run(call({ record_input: "keys", track: "Bass" }));
    await tool.run(call({ track: "Bass", record_input: "unchanged" }));

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, recordInput: "voice" },
      { ...NO_VIEW_CHANGE, track: "Bass", recordInput: "keys" },
      { ...NO_VIEW_CHANGE, track: "Bass" },
    ]);
  });

  it("says record_input is saved, is not an undo step, and that Claude still cannot record", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const field = (spec.inputSchema as { properties: { record_input: { enum: string[]; description: string } } }).properties.record_input;

    expect(field.enum).toEqual(["keys", "voice", "unchanged"]);
    expect(field.description).toContain("What R records on an instrument or drum track");
    expect(field.description).toContain("a beatbox on a drum track, whose hits land as drum notes");
    expect(field.description).toContain("saved with the project and is not an undo step");
    expect(field.description).toContain("you still cannot record");
    expect(spec.inputSchema.required).toContain("record_input");
  });

  it("asks for key snap on or off, alone or beside another change", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ key_snap: "on" }));
    await tool.run(call({ key_snap: "off", record_input: "voice" }));
    await tool.run(call({ track: "Bass", key_snap: "unchanged" }));

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, keySnap: true },
      { ...NO_VIEW_CHANGE, recordInput: "voice", keySnap: false },
      { ...NO_VIEW_CHANGE, track: "Bass" },
    ]);
  });

  it("says key_snap snaps the user's hummed takes to the project's key, is saved, and is not an undo step", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const field = (spec.inputSchema as { properties: { key_snap: { enum: string[]; description: string } } }).properties.key_snap;

    expect(field.enum).toEqual(["on", "off", "unchanged"]);
    expect(field.description).toContain("Whether the user's hummed takes snap to the project's key");
    expect(field.description).toContain("Keyboard takes are never snapped");
    expect(field.description).toContain("saved with the project and is not an undo step");
    expect(spec.inputSchema.required).toContain("key_snap");
  });

  it("asks for the metronome on, off, or left as it is", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ metronome: "on" }));
    await tool.run(call({ metronome: "off", key_snap: "on" }));
    await tool.run(call({ track: "Bass", metronome: "unchanged" }));

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, metronome: true },
      { ...NO_VIEW_CHANGE, keySnap: true, metronome: false },
      { ...NO_VIEW_CHANGE, track: "Bass" },
    ]);
  });

  it("asks for the count-in on, off, or left as it is", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ count_in: "off" }));
    await tool.run(call({ count_in: "on", metronome: "on" }));
    await tool.run(call({ track: "Bass", count_in: "unchanged" }));

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, countIn: false },
      { ...NO_VIEW_CHANGE, metronome: true, countIn: true },
      { ...NO_VIEW_CHANGE, track: "Bass" },
    ]);
  });

  it("says the count-in is saved with the project, is not an undo step, and does not let Claude record", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const field = (spec.inputSchema as { properties: { count_in: { enum: string[]; description: string } } }).properties.count_in;

    expect(field.enum).toEqual(["on", "off", "unchanged"]);
    expect(field.description).toContain("Whether R from stopped counts in one bar of clicks before recording");
    expect(field.description).toContain("saved with the project and is not an undo step");
    expect(field.description).toContain("you still cannot record");
    expect(spec.inputSchema.required).toContain("count_in");
  });

  it("asks for Snap on, off, or left as it is", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);

    await tool.run(call({ record_snap: "on" }));
    await tool.run(call({ record_snap: "off", metronome: "on" }));
    await tool.run(call({ track: "Bass", record_snap: "unchanged" }));

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, recordSnap: true },
      { ...NO_VIEW_CHANGE, metronome: true, recordSnap: false },
      { ...NO_VIEW_CHANGE, track: "Bass" },
    ]);
  });

  it("says Snap snaps the user's recordings to the Grid step, is saved, is not an undo step, and leaves quantise for a take already made", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const field = (spec.inputSchema as { properties: { record_snap: { enum: string[]; description: string } } }).properties.record_snap;

    expect(field.enum).toEqual(["on", "off", "unchanged"]);
    expect(field.description).toContain("Whether each pass the user records snaps to the Grid step");
    expect(field.description).toContain("saved with the project and is not an undo step");
    expect(field.description).toContain("use transform_notes' quantise instead");
    expect(spec.inputSchema.required).toContain("record_snap");
  });

  it("says the metronome is saved with the project and is not an undo step", () => {
    const { spec } = setViewTool(createFakeBridge(), recording().onView);
    const field = (spec.inputSchema as { properties: { metronome: { enum: string[]; description: string } } }).properties.metronome;

    expect(field.enum).toEqual(["on", "off", "unchanged"]);
    expect(field.description).toContain("Whether the metronome clicks while the transport runs, playing or recording");
    expect(field.description).toContain("saved with the project and is not an undo step");
    expect(spec.inputSchema.required).toContain("metronome");
  });

  it("refuses malformed input without asking the app", async () => {
    const { asked, onView } = recording();
    const tool = setViewTool(createFakeBridge(), onView);
    const malformed = [
      call({}),
      call({ track: " " }),
      call({ grid: "1/3" }),
      call({ show_start_bar: 5 }),
      call({ show_start_bar: 8, show_end_bar: 5 }),
      call({ select_start_bar: 1, select_end_bar: 2 }),
      call({ select: "bars" }),
      call({ select: "all" }),
      call({ select: "clip" }),
      call({ select: "clip", select_start_bar: 2, select_end_bar: 3 }),
      call({ record_input: "kazoo" }),
      call({ key_snap: "yes" }),
      call({ metronome: "loud" }),
    ];

    for (const input of malformed) await expect(tool.run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    expect(asked).toEqual([]);
  });

  it("passes on the app's refusal", async () => {
    const refusing = async (): Promise<never> => {
      throw new Error('nothing was changed: there is no track named "Keys". The tracks are: "Synth".');
    };

    await expect(setViewTool(createFakeBridge(), refusing).run(call({ track: "Keys" }))).rejects.toThrow('there is no track named "Keys"');
  });
});

describe("the set_notes_behind tool", () => {
  const call = (changed: object) => ({ all: null, track: null, on_others: null, others_here: null, ...changed });

  it("asks the app for the switch for all tracks, or a track's own two", async () => {
    const asked: ViewChange[] = [];
    const tool = setNotesBehindTool(createFakeBridge(), async (change) => {
      asked.push(change);
      return { done: ["No track's notes are drawn behind another's"], selection: null };
    });

    const result = await tool.run(call({ all: false }));
    await tool.run(call({ track: "Bass", on_others: true, others_here: false }));

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, behindAll: false },
      { ...NO_VIEW_CHANGE, behindTrack: "Bass", onOthers: true, othersHere: false },
    ]);
    expect(result).toContain("is not an undo step");
  });

  it("refuses a call that asks for nothing, or a track's switch with no track", async () => {
    const asked: ViewChange[] = [];
    const tool = setNotesBehindTool(createFakeBridge(), async (change) => {
      asked.push(change);
      return { done: [], selection: null };
    });

    for (const input of [call({}), call({ on_others: true }), call({ all: "yes" }), call({ track: "Bass" })]) {
      await expect(tool.run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    }
    expect(asked).toEqual([]);
  });
});

describe("a field of a tool that is not in use", () => {
  const UNUSED_NUMBER = 0;
  const NO_TEXT = "";
  const LEFT_AS_IT_IS = "unchanged";

  it("can be left out of a call to a tool that is not strict, which then does what the fields given ask", async () => {
    const bridge = createFakeBridge();
    const viewsAsked: ViewChange[] = [];
    const onView = async (change: ViewChange) => {
      viewsAsked.push(change);
      return { done: ["changed"], selection: null };
    };

    await writeNotesTool(bridge, () => {}).run({ track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 C4 1/4 v100", summary: "A test change." });
    await copyBarsTool(bridge, () => {}).run({ track: "Synth", from_start_bar: 1, from_end_bar: 1, to_start_bar: 2, times: 1, on_top: false, summary: "A test change." });
    await transformNotesTool(bridge, () => {}, () => [{ clipId: 1, noteId: 1 }]).run({ target: "selection", operation: "transpose", semitones: 12, summary: "A test change." });
    await setViewTool(createFakeBridge(), onView).run({ grid: "1/8" });
    await setNotesBehindTool(createFakeBridge(), onView).run({ all: "on" });
    const listed = await setAsideProposalsTool(bridge, () => {}).run({ operation: "list" });

    expect(bridge.writeCalls).toEqual([expect.objectContaining({ track: "Synth", variation: null, into: null })]);
    expect(bridge.copyCalls).toEqual([expect.objectContaining({ track: "Synth", fromStartBar: 1, toStartBar: 2, times: 1, variation: null, into: null })]);
    expect(bridge.transformCalls).toEqual([expect.objectContaining({ transform: { type: "transpose", semitones: 12 } })]);
    expect(viewsAsked).toEqual([
      { ...NO_VIEW_CHANGE, gridTicks: 480 },
      { ...NO_VIEW_CHANGE, behindAll: true },
    ]);
    expect(listed).toBe(await bridge.listSetAside());
  });

  it("is 0 for a bar, a count or a tempo, and an empty text for a track or a name", async () => {
    const bridge = createFakeBridge();
    await transformNotesTool(bridge, () => {}, () => [{ clipId: 1, noteId: 1 }]).run({
      target: "selection",
      track: NO_TEXT,
      start_bar: UNUSED_NUMBER,
      end_bar: UNUSED_NUMBER,
      operation: "transpose",
      semitones: 12,
      step: "none",
      count: UNUSED_NUMBER,
      velocity: UNUSED_NUMBER,
      percent: UNUSED_NUMBER,
      summary: "A test change.",
    });
    await setProjectTool(bridge, () => {}).run({
      length_bars: 8,
      cycle_start_bar: UNUSED_NUMBER,
      cycle_end_bar: UNUSED_NUMBER,
      cycle_start_beat: UNUSED_NUMBER,
      cycle_end_beat: UNUSED_NUMBER,
      tempo_bpm: UNUSED_NUMBER,
      key_root: "unchanged",
      key_scale: "unchanged",
    });
    await changeTrackTool(bridge, () => {}, SOUNDS).run({ operation: "add", track: NO_TEXT, name: NO_TEXT, sound: "bass" });
    await copyBarsTool(bridge, () => {}).run({
      track: NO_TEXT,
      every_track: true,
      from_start_bar: 1,
      from_end_bar: 1,
      to_start_bar: 2,
      times: 1,
      variation: NO_TEXT,
      extend: false,
      on_top: false,
      summary: "A test change.",
    });

    expect(bridge.transformCalls).toEqual([
      { notes: [{ clipId: 1, noteId: 1 }], track: null, startBar: null, endBar: null, pitches: null, transform: { type: "transpose", semitones: 12 }, summary: "A test change." },
    ]);
    expect(bridge.settingsCalls).toEqual([settingsAsked({ lengthBars: 8 })]);
    expect(bridge.trackChanges).toEqual([{ type: "add", name: null, sound: "bass" }]);
    expect(bridge.copyCalls).toMatchObject([{ track: null, variation: null }]);
  });

  it("leaves the view as it is: an empty track, 0 for bars, and the word for the Grid and the selection", async () => {
    const asked: ViewChange[] = [];
    const tool = setViewTool(createFakeBridge(), async (change) => {
      asked.push(change);
      return { done: ["done"], selection: null };
    });
    const nothing = {
      track: NO_TEXT,
      grid: LEFT_AS_IT_IS,
      show_start_bar: UNUSED_NUMBER,
      show_end_bar: UNUSED_NUMBER,
      select: LEFT_AS_IT_IS,
      select_start_bar: UNUSED_NUMBER,
      select_end_bar: UNUSED_NUMBER,
    };

    await tool.run({ ...nothing, grid: "1/8" });
    await tool.run({ ...nothing, show_start_bar: 5, show_end_bar: 8 });
    await tool.run({ ...nothing, track: "Bass", select: "bars", select_start_bar: 1, select_end_bar: 2 });

    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, gridTicks: 480 },
      { ...NO_VIEW_CHANGE, bars: { startBar: 5, endBar: 8 } },
      { ...NO_VIEW_CHANGE, track: "Bass", select: { startBar: 1, endBar: 2, startBeat: null, endBeat: null, pitches: "", how: "replace" } },
    ]);
    await expect(tool.run(nothing)).rejects.toThrow("INVALID_INPUT");
  });

  it("is 0 beside the one number an operation on a track's bars uses", async () => {
    const bridge = createFakeBridge();
    const onBars = {
      target: "bars",
      track: "Synth",
      start_bar: 1,
      end_bar: 2,
      semitones: UNUSED_NUMBER,
      step: "none",
      count: UNUSED_NUMBER,
      velocity: UNUSED_NUMBER,
      percent: UNUSED_NUMBER,
      summary: "A test change.",
    };
    const tool = transformNotesTool(bridge, () => {}, () => []);

    await tool.run({ ...onBars, operation: "scale_velocity", percent: 80 });
    await tool.run({ ...onBars, operation: "move", step: "1/16", count: -2 });

    expect(bridge.transformCalls).toEqual([
      { notes: null, track: "Synth", startBar: 1, endBar: 2, pitches: "", transform: { type: "scaleVelocity", percent: 80 }, summary: "A test change." },
      { notes: null, track: "Synth", startBar: 1, endBar: 2, pitches: "", transform: { type: "move", ticks: -480 }, summary: "A test change." },
    ]);
  });

  it("is an empty text beside the one a change to the tracks uses, and 0s beside a cycle or a key", async () => {
    const bridge = createFakeBridge();
    const tracks = changeTrackTool(bridge, () => {}, SOUNDS);
    await tracks.run({ operation: "rename", track: "Synth", name: "Lead", sound: "none" });
    await tracks.run({ operation: "delete", track: "Lead", name: NO_TEXT, sound: "none" });
    const settings = setProjectTool(bridge, () => {});
    await settings.run({
      length_bars: UNUSED_NUMBER,
      cycle_start_bar: 1,
      cycle_end_bar: 2,
      cycle_start_beat: UNUSED_NUMBER,
      cycle_end_beat: UNUSED_NUMBER,
      tempo_bpm: UNUSED_NUMBER,
      key_root: LEFT_AS_IT_IS,
      key_scale: LEFT_AS_IT_IS,
    });

    expect(bridge.trackChanges).toEqual([
      { type: "rename", track: "Synth", name: "Lead" },
      { type: "delete", track: "Lead" },
    ]);
    expect(bridge.settingsCalls).toEqual([settingsAsked({ cycleStartBar: 1, cycleEndBar: 2 })]);
  });

  it("is a word for a switch (on, off, unchanged) and -1 for a volume, 0 being silence", async () => {
    const LEAVE_VOLUME = -1;
    const bridge = createFakeBridge();
    const mix = mixTrackTool(bridge, () => {}, () => {});
    await mix.run({ track: "Bass", muted: "on", soloed: LEFT_AS_IT_IS, volume: LEAVE_VOLUME });
    await mix.run({ track: "Bass", muted: LEFT_AS_IT_IS, soloed: "off", volume: 0 });
    const asked: ViewChange[] = [];
    await setNotesBehindTool(createFakeBridge(), async (change) => {
      asked.push(change);
      return { done: ["done"], selection: null };
    }).run({ all: "off", track: "Bass", on_others: LEFT_AS_IT_IS, others_here: "on" });
    await setNotesBehindTool(createFakeBridge(), async (change) => {
      asked.push(change);
      return { done: ["done"], selection: null };
    }).run({ all: "on", track: NO_TEXT, on_others: LEFT_AS_IT_IS, others_here: LEFT_AS_IT_IS });

    expect(bridge.mixCalls).toEqual([
      { track: "Bass", muted: true, soloed: null, volumePercent: null },
      { track: "Bass", muted: null, soloed: false, volumePercent: 0 },
    ]);
    expect(asked).toEqual([
      { ...NO_VIEW_CHANGE, behindAll: false, behindTrack: "Bass", othersHere: true },
      { ...NO_VIEW_CHANGE, behindAll: true },
    ]);
  });

  it("is refused when it is none of those: a switch that is some other word", async () => {
    const bridge = createFakeBridge();

    await expect(mixTrackTool(bridge, () => {}, () => {}).run({ track: "Bass", muted: "yes", soloed: LEFT_AS_IT_IS, volume: -1 })).rejects.toThrow(
      "INVALID_INPUT",
    );
    expect(bridge.mixCalls).toEqual([]);
  });
});

describe("the pick_variation tool", () => {
  async function twoVariations() {
    const bridge = createFakeBridge();
    bridge.nextProposal = { ...bridge.nextProposal, added: [{ pitch: 60, startTick: 0, durationTicks: 240, velocity: 100, lyric: "" }] };
    for (const variation of ["busy", "sparse"]) {
      await bridge.writeNotes({ track: "Synth", startBar: 1, endBar: 1, notes: "", variation, into: bridge.openProposal?.id ?? null, summary: "" });
    }
    const picked: (number | null | undefined)[] = [];
    const pick = pickVariationTool(bridge, (project) => picked.push(project.proposal?.pickedForAll));
    return { bridge, pick, picked };
  }

  it("asks the core to pick by the track's name and the variation's label, reports the project to the app, and answers the core's summary", async () => {
    const { bridge, pick, picked } = await twoVariations();

    const answer = await pick.run({ track: "Synth", variation: " sparse " });

    expect(bridge.pickNamedCalls).toEqual([{ track: "Synth", variation: "sparse" }]);
    expect(picked).toEqual([1]);
    expect(answer).toBe('Picked variation "sparse".');
  });

  it('picks for every track with track ""', async () => {
    const { bridge, pick } = await twoVariations();

    await pick.run({ track: "", variation: "sparse" });

    expect(bridge.pickNamedCalls).toEqual([{ track: "", variation: "sparse" }]);
    expect(bridge.pickCalls).toEqual([{ trackId: null, index: 1 }]);
  });

  it("refuses with no label or a track that is not a name, asking the core nothing", async () => {
    const { bridge, pick } = await twoVariations();

    await expect(pick.run({ track: "Synth", variation: " " })).rejects.toThrow(/INVALID_INPUT: pick_variation needs variation/);
    await expect(pick.run({ track: 3, variation: "busy" })).rejects.toThrow(/INVALID_INPUT/);
    expect(bridge.pickNamedCalls).toEqual([]);
  });

  it("passes on the core's refusal and reports nothing to the app", async () => {
    const { bridge, pick, picked } = await twoVariations();
    bridge.refusePick = 'nothing was picked: the open proposal has no variation "loud".';

    await expect(pick.run({ track: "Synth", variation: "loud" })).rejects.toThrow('nothing was picked: the open proposal has no variation "loud".');
    expect(picked).toEqual([]);
  });
});

describe("the set_aside_proposals tool", () => {
  const LIST = { operation: "list", proposal: 0 };
  const bringBack = (proposal: unknown) => ({ operation: "bring_back", proposal });

  async function setAsideTwice(bridge: ReturnType<typeof createFakeBridge>) {
    for (const bar of [1, 2]) {
      await bridge.writeNotes({ track: "Synth", startBar: bar, endBar: bar, notes: "", variation: null, into: null, summary: "" });
      await bridge.rejectProposal();
    }
  }

  function tool(bridge = createFakeBridge()) {
    const broughtBack: [number, number | undefined][] = [];
    const setAside = setAsideProposalsTool(bridge, (from, project) => broughtBack.push([from, project.proposal?.id]));
    return { bridge, setAside, broughtBack };
  }

  it("says so when none are set aside, asking the core once", async () => {
    const { bridge, setAside } = tool();

    expect(await setAside.run(LIST)).toBe("No proposals are set aside.");
    expect(bridge.listCalls).toBe(1);
  });

  it("lists the ones set aside in the core's words, newest first", async () => {
    const { bridge, setAside } = tool();
    await setAsideTwice(bridge);

    expect(await setAside.run(LIST)).toBe("2: rejected; can be brought back\n1: rejected; can be brought back");
    expect(bridge.bringBackCalls).toEqual([]);
  });

  it("lists whether each can be brought back now, and why not, in the core's words", async () => {
    const { bridge, setAside } = tool();
    await setAsideTwice(bridge);
    bridge.cantBringBackBecause = (_now, kept) => (kept.id === 1 ? "bar 1 is past the end of the project (0 bars)" : null);

    expect(await setAside.run(LIST)).toBe(
      "2: rejected; can be brought back\n1: rejected; can't be brought back: bar 1 is past the end of the project (0 bars)",
    );
    expect(bridge.bringBackCalls).toEqual([]);
  });

  it("brings back the one it names, reports it to the app open under its new number, and answers the core's summary", async () => {
    const { bridge, setAside, broughtBack } = tool();
    await setAsideTwice(bridge);

    const answer = await setAside.run(bringBack(1));

    expect(bridge.bringBackCalls).toEqual([1]);
    expect(broughtBack).toEqual([[1, 3]]);
    expect(answer).toBe("Brought back proposal 1 as proposal 3, which is now open.");
  });

  it("while the user records, tells Claude to wait and brings nothing back", async () => {
    const { bridge, setAside, broughtBack } = tool();
    await setAsideTwice(bridge);
    bridge.recording = true;

    await expect(setAside.run(bringBack(1))).rejects.toThrow(CLAUDE_WAITS);

    expect(bridge.bringBackCalls).toEqual([]);
    expect(broughtBack).toEqual([]);
    expect(bridge.openProposal).toBeNull();
  });

  it("while the user records, still lists the ones set aside", async () => {
    const { bridge, setAside } = tool();
    await setAsideTwice(bridge);
    bridge.recording = true;

    expect(await setAside.run(LIST)).toBe("2: rejected; can be brought back\n1: rejected; can be brought back");
  });

  it("brings back a set-aside transform as it brings back a write", async () => {
    const { bridge, setAside, broughtBack } = tool();
    await bridge.transformNotes({ notes: null, track: "Synth", startBar: 1, endBar: 1, pitches: "", transform: { type: "transpose", semitones: 2 }, summary: "" });
    await bridge.rejectProposal();

    const answer = await setAside.run(bringBack(1));

    expect(bridge.bringBackCalls).toEqual([1]);
    expect(broughtBack).toEqual([[1, 2]]);
    expect(answer).toBe("Brought back proposal 1 as proposal 2, which is now open.");
  });

  it("lists and brings back the proposals saved with the project in an earlier session, by the numbers they were saved under", async () => {
    const { bridge, setAside, broughtBack } = tool();
    bridge.savedAs = "Song";
    await setAsideTwice(bridge);
    await bridge.saveChat([], [], null);
    bridge.pickedInOpenPanel = { name: "Waltz", project: bridge.demo };
    await bridge.openProject();
    expect(await setAside.run(LIST)).toBe("No proposals are set aside.");
    bridge.pickedInOpenPanel = { name: "Song", project: bridge.demo };
    await bridge.openProject();

    expect(await setAside.run(LIST)).toBe("2: rejected; can be brought back\n1: rejected; can be brought back");
    const answer = await setAside.run(bringBack(2));

    expect(broughtBack).toEqual([[2, 3]]);
    expect(answer).toBe("Brought back proposal 2 as proposal 3, which is now open.");
  });

  it("passes on the core's refusal of a number that is not set aside, and reports nothing to the app", async () => {
    const { bridge, setAside, broughtBack } = tool();
    await setAsideTwice(bridge);

    await expect(setAside.run(bringBack(99))).rejects.toThrow("Can't bring back: no proposal numbered 99 is set aside.");
    expect(broughtBack).toEqual([]);
  });

  it("passes on the core's reason a kept proposal cannot come back, in the words for Claude", async () => {
    const { bridge, setAside, broughtBack } = tool();
    await setAsideTwice(bridge);
    bridge.refuseBringBack = {
      said: 'Can\'t bring back: the track "\\u003cBass\\u003e" is gone',
      shown: "Can't bring back: the track \u201c<Bass>\u201d is gone",
    };

    await expect(setAside.run(bringBack(1))).rejects.toThrow('Can\'t bring back: the track "\\u003cBass\\u003e" is gone');
    expect(broughtBack).toEqual([]);
  });

  it("refuses input it cannot make sense of, without asking the core", async () => {
    const { bridge, setAside } = tool();
    const malformed = [{ proposal: 1 }, { operation: "forget", proposal: 1 }, { operation: "bring_back" }, bringBack(0), bringBack(-1), bringBack(1.5), null];

    for (const input of malformed) await expect(setAside.run(input), JSON.stringify(input)).rejects.toThrow("INVALID_INPUT");
    expect(bridge.bringBackCalls).toEqual([]);
    expect(bridge.listCalls).toBe(0);
  });

  it("tells Claude that list says whether each can come back, and to say why rather than try one that can't", () => {
    const { description } = tool().setAside.spec;

    expect(description).toContain("whether it can be brought back as the music is now or, if not, why not");
    expect(description).toContain("when list says one can't be brought back, tell the user why instead of trying");
  });

  it("has a schema strict tool use accepts", () => {
    const { inputSchema } = tool().setAside.spec;
    expect(inputSchema).toMatchObject({
      properties: { operation: { type: "string", enum: ["list", "bring_back"] }, proposal: { type: "integer" } },
      required: ["operation", "proposal"],
      additionalProperties: false,
    });
  });
});

describe("the summary each proposing tool takes for the track it changes", () => {
  const SAID = "The bass walks up to the chorus instead of sitting on the root.";
  const WRITE = { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 C4 1/4 v100", variation: "", extend: false };
  const COPY = { track: "Synth", every_track: false, from_start_bar: 1, from_end_bar: 1, to_start_bar: 2, times: 1, variation: "", extend: false, on_top: false };
  const TRANSFORM = { target: "bars", track: "Synth", start_bar: 1, end_bar: 1, operation: "transpose", semitones: 2, step: "none", count: 0, velocity: 0, percent: 0 };
  const proposing = () => {
    const bridge = createFakeBridge();
    return {
      bridge,
      tools: {
        write_notes: { tool: writeNotesTool(bridge, () => {}), input: WRITE, calls: () => bridge.writeCalls },
        copy_bars: { tool: copyBarsTool(bridge, () => {}), input: COPY, calls: () => bridge.copyCalls },
        transform_notes: { tool: transformNotesTool(bridge, () => {}, () => []), input: TRANSFORM, calls: () => bridge.transformCalls },
      },
    };
  };

  for (const name of ["write_notes", "copy_bars", "transform_notes"] as const) {
    it(`${name} sends the summary, trimmed, with the proposal`, async () => {
      const { tool, input, calls } = proposing().tools[name];

      await tool.run({ ...input, summary: `  ${SAID} ` });

      expect(calls().map((call) => call.summary)).toEqual([SAID]);
    });

    it(`${name} refuses a call without a summary, or with a blank one, saying what to give, and proposes nothing`, async () => {
      const { tool, input, calls } = proposing().tools[name];

      for (const summary of [undefined, "", "   ", 3]) {
        await expect(tool.run({ ...input, summary })).rejects.toThrow(
          `INVALID_INPUT: ${name} needs summary: one or two sentences in plain words on what this changes in the music on the track`,
        );
      }
      expect(calls()).toEqual([]);
    });

    it(`${name} requires the summary in its schema, as plain text, and is not strict`, () => {
      const { spec } = proposing().tools[name].tool;

      expect(spec.strict).toBe(false);
      expect(spec.inputSchema).toMatchObject({ required: expect.arrayContaining(["summary"]), properties: { summary: { type: "string" } } });
    });
  }
});

describe("Claude's changes while the user records", () => {
  const LEFT_AS_THEY_ARE = {
    length_bars: 0,
    cycle_start_bar: 0,
    cycle_end_bar: 0,
    cycle_start_beat: 0,
    cycle_end_beat: 0,
    tempo_bpm: 0,
    key_root: "unchanged",
    key_scale: "unchanged",
    master_volume: -1,
  };
  const recording = () => {
    const bridge = createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth"), track(2, "Hats", { sound: "drums" })] });
    bridge.recording = true;
    return bridge;
  };

  it("refuses write_notes with the words that tell Claude to wait, and proposes nothing", async () => {
    const bridge = recording();
    const proposed: unknown[] = [];

    await expect(
      writeNotesTool(bridge, (project) => proposed.push(project)).run({ track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 C4 1/4 v100", summary: "A test change." }),
    ).rejects.toThrow(CLAUDE_WAITS);
    expect(proposed).toEqual([]);
    expect(bridge.openProposal).toBeNull();
  });

  it("refuses set_project with a tempo, even beside the master volume", async () => {
    const bridge = recording();
    const applied: unknown[] = [];

    await expect(setProjectTool(bridge, (result) => applied.push(result)).run({ ...LEFT_AS_THEY_ARE, tempo_bpm: 100, master_volume: 70 })).rejects.toThrow(CLAUDE_WAITS);
    expect(applied).toEqual([]);
  });

  it("still sets the mix: mix_track, change_track set_pan and set_project with only the master volume", async () => {
    const bridge = recording();

    await expect(mixTrackTool(bridge, () => {}, () => {}).run({ track: "Hats", muted: true, soloed: null, volume: null })).resolves.toBe('Done: "Hats" set.');
    await expect(
      changeTrackTool(bridge, () => {}, SOUNDS).run({ operation: "set_pan", track: "Hats", name: null, sound: "none", amount: -30 }),
    ).resolves.toBe('Done: Panned "Hats" C → L30.');
    await expect(setProjectTool(bridge, () => {}).run({ ...LEFT_AS_THEY_ARE, master_volume: 70 })).resolves.toBe("Done: Master volume 100% → 70%.");
  });
});

describe("the export_track tool's how-to", () => {
  const { description } = exportTrackTool(async () => null, () => {}).spec;

  it("gives each singer's steps, the Spanish check and the Insert Lyrics fallback", () => {
    expect(description).toMatch(/For Synthesizer V: in Synthesizer V's window, on a track of its own, choose File → Import → Import Project…, then New Project/);
    expect(description).toMatch(/Spanish for Spanish words/);
    expect(description).toMatch(/as one line of text, one syllable per note, ready to paste with Insert Lyrics…/);
    expect(description).toMatch(/For Vocaloid: [^]*unlock the phonetic symbols[^]*Job → Convert Phonemes to Match Language/);
  });

  it("refuses a call that names no track, without opening the save panel", async () => {
    const asked: string[] = [];
    const tool = exportTrackTool(async (name) => (asked.push(name), null), () => {});

    await expect(tool.run({ track: " " })).rejects.toThrow("INVALID_INPUT: track must name the track to export, exactly as listed.");
    await expect(tool.run({})).rejects.toThrow("INVALID_INPUT");
    expect(asked).toEqual([]);
  });

  it("says what inside a singer's window is out of Claude's sight, and that it changes nothing", () => {
    expect(description).toMatch(/Everything inside a singer's window is out of your sight: the words, phonemes, language and tempo as set or edited there/);
    expect(description).toMatch(/It changes nothing in the project\.$/);
  });
});

describe("a check reported to the app", () => {
  const found = { checker: "voice leading", trackId: 2, notes: [], bar: 1, beat: 1, about: "", what: "", why: "" };

  it("runs on the open project, records its findings on the tracks checked and gives its words", async () => {
    const recorded: unknown[] = [];
    const check = checkReported(
      "voice leading",
      (project, asked: string) => ({ told: `${asked} on ${project.lengthBars} bars`, trackIds: [1, 2], findings: [found] }),
      () => emptyProject,
      (...reported) => recorded.push(reported),
    );

    expect(await check("checked")).toBe(`checked on ${emptyProject.lengthBars} bars`);
    expect(recorded).toEqual([["voice leading", [1, 2], [found]]]);
  });

  it("refuses with no project open and records nothing", async () => {
    const recorded: unknown[] = [];
    const check = checkReported("voice leading", () => ({ told: "", trackIds: [], findings: [] }), () => null, (...reported) => recorded.push(reported));

    await expect(check("checked")).rejects.toThrow("No project is open.");
    expect(recorded).toEqual([]);
  });
});
