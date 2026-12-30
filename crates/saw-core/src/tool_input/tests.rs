use serde_json::{Value, json};

use crate::Grid;
use super::{Fields, PLUGIN_OPERATIONS, TransformAsked, change_track, notes, operations_of, tool_request};
use crate::{MAX_TRANSFORM_OPERATIONS, Transform, TransformError};

fn asked(tool: &str, fields: Value) -> Value {
    let said = fields.to_string();
    tool_request(tool, &fields, &said).unwrap_or_else(|refusal| panic!("{tool} {said} was refused: {refusal}"))
}

fn refusal(tool: &str, fields: Value) -> String {
    let said = fields.to_string();
    tool_request(tool, &fields, &said).expect_err("a refusal")
}

#[test]
fn read_region_reads_the_bars_named_and_refuses_others_quoting_the_input() {
    assert_eq!(asked("read_region", json!({ "start_bar": 2, "end_bar": 5 })), json!({ "startBar": 2, "endBar": 5 }));
    assert_eq!(
        refusal("read_region", json!({ "start_bar": 0, "end_bar": 2 })),
        r#"INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got {"end_bar":2,"start_bar":0}"#
    );
    assert_eq!(
        tool_request("read_region", &Value::Null, "undefined"),
        Err("INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got undefined".to_string())
    );
}

#[test]
fn write_notes_takes_a_trimmed_label_and_extend_left_out_as_false() {
    let write = json!({ "track": "Synth", "start_bar": 1, "end_bar": 2, "notes": "1.1.000 C4 1/4 v100", "variation": " sparser ", "summary": "A sparser line." });
    assert_eq!(
        asked("write_notes", write),
        json!({ "track": "Synth", "startBar": 1, "endBar": 2, "notes": "1.1.000 C4 1/4 v100", "variation": "sparser", "extend": false, "summary": "A sparser line." })
    );
}

#[test]
fn write_notes_refuses_a_field_that_is_not_what_it_takes() {
    let words = "INVALID_INPUT: write_notes needs track (its name), start_bar and end_bar (whole numbers from 1), \
notes (text, one note per line), variation (a short label, or empty for none) and extend (true or false). Got ";
    for fields in [json!({ "track": "Synth", "start_bar": 1, "end_bar": 1.5, "notes": "" }), json!({ "track": "Synth", "start_bar": 1, "end_bar": 2, "notes": "", "extend": null })] {
        assert_eq!(refusal("write_notes", fields.clone()), format!("{words}{fields}"));
    }
}

#[test]
fn copy_bars_names_one_track_or_every_track_but_not_both() {
    let copy = json!({ "from_start_bar": 1, "from_end_bar": 4, "to_start_bar": 5, "times": 3, "variation": null, "on_top": false, "summary": "The verse three times." });
    let on = |more: Value| {
        let mut fields = copy.clone();
        fields.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        fields
    };
    assert_eq!(asked("copy_bars", on(json!({ "track": "Synth" })))["track"], json!("Synth"));
    assert_eq!(asked("copy_bars", on(json!({ "every_track": true })))["track"], Value::Null);
    let both = refusal("copy_bars", on(json!({ "track": "Synth", "every_track": true })));
    assert!(both.starts_with(
        "INVALID_INPUT: copy_bars needs track (its name) with every_track false, or track \"\" with every_track true; from_start_bar, \
from_end_bar and to_start_bar (whole numbers from 1), to_track (the track the copies go on, or \"\" for the same track), times (a whole number from 1 to 999), variation (a label, or empty for none), extend (true or false), on_top (true or false) and to_beat (the beat of to_start_bar the first copy starts on, a whole number from 1, or 0 for the bar line), and source (\"bars\", or \"selection\" for the notes selected). Got "
    ));
    assert!(refusal("copy_bars", on(json!({ "track": "Synth", "times": 1000 }))).starts_with("INVALID_INPUT: copy_bars needs"));
}

#[test]
fn copy_bars_reads_on_top_and_refuses_it_left_out_or_not_true_or_false() {
    let copy = json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 2, "times": 1, "variation": "", "summary": "Bar 1 over bar 2." });
    let with_on_top = |on_top: Value| {
        let mut fields = copy.clone();
        fields["on_top"] = on_top;
        fields
    };
    assert_eq!(asked("copy_bars", with_on_top(json!(true)))["onTop"], json!(true));
    assert_eq!(asked("copy_bars", with_on_top(json!(false)))["onTop"], json!(false));
    for refused in [copy.clone(), with_on_top(Value::Null), with_on_top(json!("yes")), with_on_top(json!(1))] {
        assert!(refusal("copy_bars", refused).contains("on_top (true or false) and to_beat"));
    }
}

#[test]
fn copy_bars_reads_to_beat_as_a_whole_number_from_0_and_left_out_as_the_bar_line() {
    let copy = json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 3, "times": 1, "variation": "", "on_top": false, "summary": "Bar 1 from beat 3 of bar 3." });
    let with_to_beat = |to_beat: Value| {
        let mut fields = copy.clone();
        fields["to_beat"] = to_beat;
        fields
    };
    assert_eq!(asked("copy_bars", with_to_beat(json!(3)))["toBeat"], json!(3));
    assert_eq!(asked("copy_bars", with_to_beat(json!(0)))["toBeat"], json!(0));
    assert_eq!(asked("copy_bars", copy.clone())["toBeat"], json!(0));
    for refused in [with_to_beat(json!(-1)), with_to_beat(json!(1.5)), with_to_beat(json!("3"))] {
        assert!(refusal("copy_bars", refused).contains("and to_beat (the beat of to_start_bar the first copy starts on, a whole number from 1, or 0 for the bar line), and source"));
    }
}

#[test]
fn copy_bars_reads_source_as_bars_or_the_selection_and_left_out_as_bars() {
    let bars = json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 3, "times": 1, "on_top": false, "summary": "Bar 1 again." });
    let selection = json!({ "source": "selection", "to_start_bar": 6, "to_beat": 3, "times": 2, "on_top": true, "summary": "The fill twice." });

    assert_eq!(asked("copy_bars", bars.clone())["source"], json!("bars"));
    assert_eq!(
        asked("copy_bars", selection.clone()),
        json!({ "source": "selection", "track": null, "toTrack": null, "fromStartBar": 0, "fromEndBar": 0, "toStartBar": 6, "toBeat": 3, "times": 2, "variation": null, "extend": false, "onTop": true, "summary": "The fill twice." })
    );
    let mut on_the_synth = selection.clone();
    on_the_synth["track"] = json!("Synth");
    assert_eq!(asked("copy_bars", on_the_synth)["track"], json!("Synth"));
    let mut neither = bars;
    neither["source"] = json!("notes");
    assert!(refusal("copy_bars", neither).contains("and source (\"bars\", or \"selection\" for the notes selected). Got "));
}

#[test]
fn copy_bars_of_the_selection_refuses_bars_every_track_or_a_copy_in_place_each_in_its_own_words() {
    let selection = json!({ "source": "selection", "to_start_bar": 6, "times": 1, "on_top": true, "summary": "The fill." });
    let with = |name: &str, value: Value| {
        let mut fields = selection.clone();
        fields[name] = value;
        fields
    };

    assert!(refusal("copy_bars", with("from_start_bar", json!(2))).starts_with("INVALID_INPUT: copy_bars with source \"selection\" copies the notes selected, not bars"));
    assert!(refusal("copy_bars", with("every_track", json!(true))).starts_with("INVALID_INPUT: copy_bars with source \"selection\" copies the notes selected on their one track"));
    let in_place = refusal("copy_bars", with("on_top", json!(false)));
    assert!(in_place.contains("clear those bars with write_notes in the same proposal first, then copy the selection on top."), "{in_place}");
}

#[test]
fn copy_bars_of_the_selection_reads_to_start_bar_0_as_straight_after_it_but_not_on_a_beat_and_bars_never_at_0() {
    let duplicate = json!({ "source": "selection", "to_start_bar": 0, "to_beat": 0, "times": 2, "on_top": true, "summary": "The fill twice more." });
    let mut on_a_beat = duplicate.clone();
    on_a_beat["to_beat"] = json!(3);
    let bars_at_0 = json!({ "source": "bars", "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 0, "times": 1, "on_top": false, "summary": "Bar 1 again." });

    assert_eq!((asked("copy_bars", duplicate.clone())["toStartBar"].clone(), asked("copy_bars", duplicate)["toBeat"].clone()), (json!(0), json!(0)));
    assert_eq!(
        refusal("copy_bars", on_a_beat),
        "INVALID_INPUT: copy_bars with source \"selection\" and to_start_bar 0 puts the copy straight after the selection, so \
         to_beat is 0. To start the copy on a beat, give its bar as to_start_bar too. Got {\"on_top\":true,\"source\":\"selection\",\"summary\":\"The fill twice more.\",\"times\":2,\"to_beat\":3,\"to_start_bar\":0}"
    );
    assert!(refusal("copy_bars", bars_at_0).starts_with("INVALID_INPUT: copy_bars needs track"));
}

#[test]
fn transform_notes_reads_an_operation_on_bars_or_the_selection() {
    assert_eq!(
        asked("transform_notes", json!({ "target": "bars", "track": "Synth", "start_bar": 2, "end_bar": 3, "operations": [{ "operation": "move", "step": "1/8", "count": -2 }], "extend": false, "summary": "The synth a beat early." })),
        json!({ "target": "bars", "track": "Synth", "startBar": 2, "endBar": 3, "pitches": "", "transforms": [{ "type": "move", "ticks": -960 }], "extend": false, "summary": "The synth a beat early." })
    );
    assert_eq!(
        asked("transform_notes", json!({ "target": "selection", "operations": [{ "operation": "set_velocity", "velocity": 90 }], "extend": true, "summary": "Every hit as hard." })),
        json!({ "target": "selection", "transforms": [{ "type": "setVelocity", "velocity": 90 }], "extend": true, "summary": "Every hit as hard." })
    );
}

#[test]
fn transform_notes_reads_its_operations_in_order_each_with_its_placeholders_left_unused() {
    let up_a_fifth_and_softer = json!([
        { "operation": "transpose", "semitones": 7, "step": "none", "count": 0, "velocity": 0, "percent": 0 },
        { "operation": "scale_velocity", "semitones": 0, "step": "none", "count": 0, "velocity": 0, "percent": 80 },
    ]);

    let read = asked("transform_notes", json!({ "target": "selection", "operations": up_a_fifth_and_softer, "extend": false, "summary": "Up a fifth, softer." }));

    assert_eq!(read["transforms"], json!([{ "type": "transpose", "semitones": 7 }, { "type": "scaleVelocity", "percent": 80 }]));
}

#[test]
fn transform_notes_refuses_no_operations_and_any_one_it_cannot_read() {
    let with = |operations: Value| json!({ "target": "selection", "operations": operations, "extend": false, "summary": "x" });
    let up = json!({ "operation": "transpose", "semitones": 7 });

    for wrong in [json!([]), json!([up, { "operation": "tidy" }]), json!([up, { "operation": "scale_velocity", "percent": 0 }]), json!(up)] {
        assert!(refusal("transform_notes", with(wrong.clone())).starts_with("INVALID_INPUT: transform_notes needs"), "{wrong}");
    }
    let flat_as_before = json!({ "target": "selection", "operation": "transpose", "semitones": 7, "summary": "x" });
    assert!(refusal("transform_notes", flat_as_before).contains("operations (a list of one or more, done in order"));
}

fn softer_by_one_on_bars(times: usize) -> Value {
    let operations = vec![json!({ "operation": "change_velocity", "velocity": -1 }); times];
    json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 2, "operations": operations, "extend": false, "summary": "Softer." })
}

#[test]
fn transform_notes_reads_as_many_operations_as_the_cap() {
    let read = asked("transform_notes", softer_by_one_on_bars(MAX_TRANSFORM_OPERATIONS));

    assert_eq!(read["transforms"].as_array().map(Vec::len), Some(MAX_TRANSFORM_OPERATIONS));
}

#[test]
fn transform_notes_refuses_more_operations_than_the_cap_naming_the_limit() {
    let refused = refusal("transform_notes", softer_by_one_on_bars(MAX_TRANSFORM_OPERATIONS + 1));

    assert_eq!(refused, TransformError::TooManyOperations { asked: MAX_TRANSFORM_OPERATIONS + 1 }.to_string());
}

#[test]
fn transform_notes_over_bars_keeps_to_the_pitches_named() {
    assert_eq!(
        asked("transform_notes", json!({ "target": "bars", "track": "Drums", "start_bar": 1, "end_bar": 2, "pitches": "closed-hat, open-hat", "operations": [{ "operation": "change_velocity", "velocity": -10 }], "summary": "Softer hats." })),
        json!({ "target": "bars", "track": "Drums", "startBar": 1, "endBar": 2, "pitches": "closed-hat, open-hat", "transforms": [{ "type": "changeVelocity", "amount": -10 }], "extend": false, "summary": "Softer hats." })
    );
}

#[test]
fn transform_notes_refuses_pitches_with_the_selection() {
    let refused = refusal("transform_notes", json!({ "target": "selection", "pitches": "closed-hat", "operations": [{ "operation": "change_velocity", "velocity": -10 }], "summary": "Softer hats." }));

    assert!(refused.starts_with("INVALID_INPUT: transform_notes needs target"), "{refused}");
    assert!(refused.contains("pitches is \"\" unless target is \"bars\""), "{refused}");
}

fn proposing_calls() -> [(&'static str, Value); 3] {
    [
        ("write_notes", json!({ "track": "Synth", "start_bar": 1, "end_bar": 1, "notes": "" })),
        ("copy_bars", json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 2, "times": 1, "on_top": false })),
        ("transform_notes", json!({ "target": "selection", "operations": [{ "operation": "transpose", "semitones": 2 }] })),
    ]
}

#[test]
fn each_proposing_tool_takes_the_summary_of_the_track_it_changes_trimmed() {
    for (tool, mut fields) in proposing_calls() {
        fields["summary"] = json!("  The bass walks up to the chorus. ");
        assert_eq!(asked(tool, fields)["summary"], json!("The bass walks up to the chorus."), "{tool}");
    }
}

#[test]
fn each_proposing_tool_refuses_a_call_without_a_summary_or_with_a_blank_one_saying_what_to_give() {
    for (tool, fields) in proposing_calls() {
        for summary in [None, Some(json!("")), Some(json!("   ")), Some(json!(3))] {
            let mut fields = fields.clone();
            if let Some(summary) = summary {
                fields["summary"] = summary;
            }
            assert_eq!(
                refusal(tool, fields.clone()),
                format!(
                    "INVALID_INPUT: {tool} needs summary: one or two sentences in plain words on what this changes in the music on the track, \
                     for example \"A four-on-the-floor kick with off-beat hats, busier in bar 8.\", never a count of notes. Got {fields}"
                )
            );
        }
    }
}

#[test]
fn transform_notes_refuses_saying_every_operation_with_its_fields_and_values() {
    assert_eq!(
        refusal("transform_notes", json!({ "target": "everything", "operations": [{ "operation": "transpose", "semitones": 2 }] })),
        "INVALID_INPUT: transform_notes needs target (\"selection\", or \"bars\" with track, start_bar and end_bar, and pitches naming the pitches or pads \
to keep to, separated by commas, or \"\" for every pitch; pitches is \"\" unless target is \"bars\"), operations (a list of one or more, done in order, \
each an operation with its own value: transpose with semitones (a whole number, not 0, at most 127 either way), quantise with step (1/4, 1/8, 1/16, 1/32), swing with step and percent (step 1/8 or 1/16, percent a whole number from 50 (straight) to 75), snap_ends with step (1/4, 1/8, 1/16, 1/32), \
set_velocity with velocity (1 to 127), scale_velocity with percent (a whole number above 0), change_velocity with velocity (a whole number, not 0, at most 126 either way, \
negative for softer), move with step and count (a whole number, not 0, negative for earlier), set_length with step and count (a whole number from 1), \
change_length with step and count (a whole number, not 0, negative for shorter), scale_length with percent (a whole number above 0), \
or shift_pad with count (a whole number, not 0, negative for down); count is at most 32000 either way) and extend (true or false). \
Got {\"operations\":[{\"operation\":\"transpose\",\"semitones\":2}],\"target\":\"everything\"}"
    );
    for wrong in [json!({ "operation": "transpose", "semitones": 0 }), json!({ "operation": "quantise", "step": "constructor" }), json!({ "operation": "tidy" })] {
        let fields = json!({ "target": "selection", "operations": [wrong] });
        assert!(refusal("transform_notes", fields).starts_with("INVALID_INPUT: transform_notes needs"), "{wrong}");
    }
}

#[test]
fn set_project_reads_the_settings_named_the_rest_left_alone() {
    assert_eq!(
        asked("set_project", json!({ "tempo_bpm": 96.5, "key_root": "F#", "key_scale": "dorian" })),
        json!({
            "timeSignature": null, "lengthBars": null, "cycleStartBar": null, "cycleEndBar": null, "cycleStartBeat": null, "cycleEndBeat": null, "cycleOn": null,
            "tempoBpm": 96.5, "key": { "root": 6, "scale": "dorian" }, "clearKey": false, "masterVolume": null
        })
    );
    assert_eq!(asked("set_project", json!({ "key_root": "none" }))["clearKey"], json!(true));
}

#[test]
fn set_project_reads_a_time_signature_as_its_two_numbers_and_unchanged_as_leaving_it() {
    assert_eq!(asked("set_project", json!({ "time_signature": "6/8" }))["timeSignature"], json!({ "numerator": 6, "denominator": 8 }));
    let left = super::fields_read_for("set_project", &json!({ "time_signature": "unchanged", "tempo_bpm": 90 }));
    assert_eq!(asked("set_project", left)["timeSignature"], json!(null));
    for wrong in [json!({ "time_signature": "waltz" }), json!({ "time_signature": "3/" }), json!({ "time_signature": 3 })] {
        assert!(refusal("set_project", wrong.clone()).starts_with("INVALID_INPUT: set_project needs"), "{wrong}");
    }
}

#[test]
fn set_project_reads_the_master_volume_alone_as_asking_for_something_and_minus_1_as_leaving_it() {
    assert_eq!(asked("set_project", json!({ "master_volume": 70 }))["masterVolume"], json!(70));
    assert_eq!(asked("set_project", json!({ "master_volume": 0 }))["masterVolume"], json!(0));
    let left = super::fields_read_for("set_project", &json!({ "master_volume": -1, "tempo_bpm": 90 }));
    assert_eq!(asked("set_project", left)["masterVolume"], json!(null), "-1 is the empty value");
    assert_eq!(asked("set_project", json!({ "master_volume": 120 }))["masterVolume"], json!(120), "the core gives the reason past 100");
    for wrong in [json!({ "master_volume": -2 }), json!({ "master_volume": 70.5 }), json!({ "master_volume": 256 }), json!({ "master_volume": "70" })] {
        assert!(refusal("set_project", wrong.clone()).starts_with("INVALID_INPUT: set_project needs"), "{wrong}");
    }
}

#[test]
fn a_call_naming_the_old_reverb_is_refused_pointing_to_sends_whichever_tool_names_it() {
    for (tool, fields) in [
        ("set_project", json!({ "master_volume": 80, "reverb_size": 80 })),
        ("set_project", json!({ "reverb_mix": -1 })),
        ("change_track", json!({ "operation": "set_send", "track": "Snare", "amount": 25 })),
        ("change_track", json!({ "operation": "set_curve", "track": "Snare", "setting": "send", "points": [] })),
        ("set_view", json!({ "send_knobs": "on" })),
    ] {
        let words = refusal(tool, fields.clone());
        assert!(words.starts_with("INVALID_INPUT: nothing was changed: SAW's old shared reverb was taken out"), "{tool} {fields}: {words}");
        assert!(words.ends_with("send tracks to that bus with sends."), "{tool} {fields}: {words}");
    }
}

#[test]
fn set_project_reads_the_cycle_turned_on_or_off_alone() {
    assert_eq!(asked("set_project", json!({ "cycle": false }))["cycleOn"], json!(false));
    assert_eq!(asked("set_project", json!({ "cycle": true }))["cycleOn"], json!(true));
    assert_eq!(asked("set_project", json!({ "cycle": null, "tempo_bpm": 90 }))["cycleOn"], json!(null));
}

#[test]
fn set_project_refuses_asking_for_nothing_a_flat_or_beats_without_their_bars() {
    let words = "INVALID_INPUT: set_project needs at least one of time_signature (one of 4/4 3/4 2/4 5/4 6/8 12/8), length_bars (a whole number from 1), cycle_start_bar with cycle_end_bar \
(whole numbers from 1, both or neither; with them, cycle_start_beat and cycle_end_beat, whole numbers from 1, for a cycle that starts or ends inside a bar), \
cycle (\"on\" or \"off\"), tempo_bpm (a number), the key (key_root, one of C C# D D# E F F# G G# A A# B, with key_scale; or key_root \"none\" with key_scale \"unchanged\"), \
master_volume (a whole number from 0 to 100); 0 leaves a setting alone, \"unchanged\" leaves the time signature, the cycle or \
the key alone, and -1 the master volume. Got ";
    for fields in [json!({}), json!({ "key_root": "Bb", "key_scale": "major" }), json!({ "cycle_start_beat": 2 }), json!({ "cycle": "sometimes" })] {
        assert_eq!(refusal("set_project", fields.clone()), format!("{words}{fields}"));
    }
}

#[test]
fn set_project_refuses_a_scale_there_is_not_naming_the_ones_the_core_has() {
    assert_eq!(
        refusal("set_project", json!({ "key_root": "C", "key_scale": "blues" })),
        "INVALID_INPUT: there is no scale \"blues\". The scales are major, minor, dorian, phrygian, lydian, mixolydian, locrian, major-pentatonic, minor-pentatonic."
    );
}

#[test]
fn change_track_reads_each_operation() {
    assert_eq!(asked("change_track", json!({ "operation": "add", "sound": "bass", "name": " Low " })), json!({ "type": "add", "name": "Low", "sound": "bass" }));
    assert_eq!(asked("change_track", json!({ "operation": "add", "sound": "audio" })), json!({ "type": "add", "name": null, "sound": "audio" }));
    assert_eq!(asked("change_track", json!({ "operation": "set_glide", "track": "Bass", "amount": 0 })), json!({ "type": "setGlide", "track": "Bass", "ms": 0 }));
    assert_eq!(asked("change_track", json!({ "operation": "set_pan", "track": "Hats", "amount": -30 })), json!({ "type": "setPan", "track": "Hats", "pan": -30 }));
    assert_eq!(asked("change_track", json!({ "operation": "set_pan", "track": "Hats", "amount": 100 })), json!({ "type": "setPan", "track": "Hats", "pan": 100 }));
    assert_eq!(asked("change_track", json!({ "operation": "set_pan", "track": "Hats", "amount": -100 })), json!({ "type": "setPan", "track": "Hats", "pan": -100 }));
}

#[test]
fn change_track_reads_set_curve_with_its_setting_and_points_and_no_track_for_the_master() {
    let fade_in = json!([{ "at": "1.1.000", "value": 0, "bend": -50 }, { "at": "5.3", "value": 80, "bend": 0 }]);
    assert_eq!(
        asked("change_track", json!({ "operation": "set_curve", "track": "Strings", "setting": "volume", "points": fade_in })),
        json!({ "type": "setCurve", "track": "Strings", "setting": "volume", "to": "", "place": 0, "points": fade_in })
    );
    assert_eq!(
        asked("change_track", json!({ "operation": "set_curve", "track": "Strings", "setting": "volume", "points": [{ "at": "2", "value": 10 }] })),
        json!({ "type": "setCurve", "track": "Strings", "setting": "volume", "to": "", "place": 0, "points": [{ "at": "2", "value": 10, "bend": 0 }] }),
        "a point given without a bend is straight"
    );
    assert_eq!(
        asked("change_track", json!({ "operation": "set_curve", "track": "", "setting": "master_volume", "points": [] })),
        json!({ "type": "setCurve", "track": "", "setting": "master_volume", "to": "", "place": 0, "points": [] })
    );
    for (setting, points) in [(json!("none"), json!([])), (json!("tempo"), json!([])), (json!("pan"), json!(null)), (json!("pan"), json!([{ "bar": 1, "value": 1 }])), (json!("pan"), json!([{ "at": 3, "value": 1 }])), (json!("pan"), json!([{ "at": "3", "value": 1, "bend": 0.5 }]))] {
        let words = refusal("change_track", json!({ "operation": "set_curve", "track": "Hats", "setting": setting, "points": points }));
        assert!(words.contains("set_curve with setting (volume, pan, master_volume, send or control)"), "{words}");
    }
}

#[test]
fn change_track_reads_a_knobs_curve_by_the_effects_place_in_amount_and_the_knob_in_name_with_values_as_numbers_or_names() {
    let points = json!([{ "at": "1", "value": 400, "bend": 0 }, { "at": "5", "value": "Low-pass", "bend": 0 }, { "at": "9", "value": "0.5 s", "bend": 0 }]);
    assert_eq!(
        asked("change_track", json!({ "operation": "set_curve", "track": "Keys", "setting": "control", "name": "Cutoff", "amount": 2, "points": points })),
        json!({ "type": "setCurve", "track": "Keys", "setting": "control", "to": "Cutoff", "place": 2, "points": points })
    );
    for fields in [
        json!({ "operation": "set_curve", "track": "Keys", "setting": "control", "name": "", "amount": 1, "points": [] }),
        json!({ "operation": "set_curve", "track": "Keys", "setting": "control", "name": "Cutoff", "amount": -1, "points": [] }),
        json!({ "operation": "set_curve", "track": "Keys", "setting": "control", "name": "Cutoff", "amount": 1, "points": [{ "at": "1", "value": null }] }),
    ] {
        let words = refusal("change_track", fields.clone());
        assert!(words.contains("amount (for control, the effect's place among the strip's effects, from 1)"), "{fields}: {words}");
    }
}

#[test]
fn change_track_reads_a_send_and_a_send_curve_by_the_bus_in_name() {
    assert_eq!(
        asked("change_track", json!({ "operation": "set_send", "track": "Keys", "name": "Reverb", "amount": 100 })),
        json!({ "type": "setSend", "track": "Keys", "to": "Reverb", "amount": 100 })
    );
    assert_eq!(asked("change_track", json!({ "operation": "remove_send", "track": "Echo", "name": "Reverb" })), json!({ "type": "removeSend", "track": "Echo", "to": "Reverb" }));
    assert_eq!(
        asked("change_track", json!({ "operation": "change_point", "track": "Keys", "setting": "send", "name": "Reverb", "points": [{ "at": "9", "value": 0 }] })),
        json!({ "type": "changePoint", "track": "Keys", "setting": "send", "to": "Reverb", "place": 0, "points": [{ "at": "9", "value": 0, "bend": 0 }] })
    );
    for fields in [
        json!({ "operation": "set_send", "track": "Keys", "name": "Reverb", "amount": 101 }),
        json!({ "operation": "set_send", "track": "Keys", "name": "Reverb", "amount": -1 }),
        json!({ "operation": "remove_send", "track": "Keys", "name": 3 }),
        json!({ "operation": "set_send", "name": "Reverb", "amount": 10 }),
    ] {
        let words = refusal("change_track", fields.clone());
        assert!(words.contains("set_send with track (the track or bus sending), name (the bus it sends to) and amount (0 to 100)"), "{fields}: {words}");
    }
}

#[test]
fn change_track_reads_change_point_with_the_point_as_it_is_and_what_it_becomes() {
    let moved = json!([{ "at": "3.2.000", "value": 50, "bend": 0 }, { "at": "4", "value": 80, "bend": 30 }]);
    assert_eq!(
        asked("change_track", json!({ "operation": "change_point", "track": "Strings", "setting": "pan", "points": moved })),
        json!({ "type": "changePoint", "track": "Strings", "setting": "pan", "to": "", "place": 0, "points": moved })
    );
    assert_eq!(
        asked("change_track", json!({ "operation": "change_point", "track": "", "setting": "master_volume", "points": [{ "at": "9", "value": 0 }] })),
        json!({ "type": "changePoint", "track": "", "setting": "master_volume", "to": "", "place": 0, "points": [{ "at": "9", "value": 0, "bend": 0 }] })
    );
    let words = refusal("change_track", json!({ "operation": "change_point", "track": "Hats", "setting": "none", "points": [] }));
    assert!(words.contains("change_point with setting, track, name (for send or control), amount (for control) and points"), "{words}");
}

#[test]
fn change_track_reads_duplicate_rename_delete_and_set_sound_by_the_track_they_act_on() {
    assert_eq!(asked("change_track", json!({ "operation": "duplicate", "track": "Bass" })), json!({ "type": "duplicate", "track": "Bass", "name": null }));
    assert_eq!(
        asked("change_track", json!({ "operation": "duplicate", "track": "Bass", "name": " Low " })),
        json!({ "type": "duplicate", "track": "Bass", "name": "Low" })
    );
    assert_eq!(asked("change_track", json!({ "operation": "rename", "track": "Bass", "name": " Low " })), json!({ "type": "rename", "track": "Bass", "name": "Low" }));
    assert_eq!(asked("change_track", json!({ "operation": "delete", "track": "Bass" })), json!({ "type": "delete", "track": "Bass" }));
    assert_eq!(asked("change_track", json!({ "operation": "set_sound", "track": "Bass", "sound": "drums" })), json!({ "type": "setSound", "track": "Bass", "sound": "drums" }));
}

#[test]
fn change_track_refuses_an_operation_it_does_not_know_or_one_without_its_track() {
    for fields in [
        json!({ "operation": "mute", "track": "Bass" }),
        json!({ "track": "Bass" }),
        json!({ "operation": "delete" }),
        json!({ "operation": "add" }),
        json!({ "operation": "rename", "track": "Bass" }),
        json!({ "operation": "set_pan", "track": "Bass" }),
    ] {
        let words = refusal("change_track", fields.clone());
        assert!(words.starts_with("INVALID_INPUT: change_track needs operation with what it acts on: "), "{fields}: {words}");
        assert!(words.ends_with(&format!("Got {fields}")), "{fields}: {words}");
    }
}

#[test]
fn change_track_refuses_an_operation_without_what_it_acts_on() {
    assert_eq!(
        refusal("change_track", json!({ "operation": "set_glide", "track": "Bass", "amount": 1001 })),
        "INVALID_INPUT: change_track needs operation with what it acts on: add with sound (and name, or empty to have it numbered by its place, \"Track 2\"), \
duplicate with track (and name, or empty to have it named after the original), rename with track and name, delete with track, \
move with track and amount (the place to move it to among the tracks, from 1 at the top), set_sound with track and sound, \
set_glide with track and amount (the glide time: a whole number of milliseconds from 0 to 1000), \
set_pan with track and amount (the pan: a whole number from -100, hard left, to 100, hard right, 0 at the centre), \
set_curve with setting (volume, pan, master_volume, send or control), track (\"\" for master_volume or the master's effects), \
name (for send, the bus sent to; for control, the knob as plugin_controls lists it), amount (for control, the effect's place among the strip's effects, from 1) and points (a list of \
{at, value, bend}, at a moment such as \"3.2.000\", value a whole number, or for control the knob's value in its units or one of its named values as a string, \
and bend one from -100 to 100, 0 straight; an empty list clears the curve), \
change_point with setting, track, name (for send or control), amount (for control) and points (the point as it is, then what it becomes, or alone to delete it), \
set_plugin with track and plugin (the id of an instrument plugin SAW has found), clear_plugin with track, \
add_effect with track (\"\" for the master) and plugin (the id of an effect plugin SAW has found), \
remove_effect with track (\"\" for the master) and amount (the effect's place among its effects, from 1), \
move_effect with track (\"\" for the master), amount (the effect's place among its effects, from 1) and name (the track to move it onto, last among its effects, or \"\" for the master), \
effect_off or effect_on with track (\"\" for the master) and amount (the effect's place among its effects, from 1), \
set_sound_settings with track and sound_settings (settings and values, such as \"breath 0.3, vibrato 0.01\", or \"default\"), set_plugin_controls with track (\"\" for the master), amount (0 for the instrument plugin, n for effect n) and controls (each control's name as plugin_controls lists it with its value, such as \"Cutoff 1200, Shape Saw\"), \
add_bus with name (or empty to have it numbered, \"Bus 1\"), rename_bus with track (the bus) and name, delete_bus with track (the bus), \
route with track and name (the bus it goes to, or empty for Master), \
set_send with track (the track or bus sending), name (the bus it sends to) and amount (0 to 100), \
or remove_send with track and name (the bus it sends to). \
Got {\"amount\":1001,\"operation\":\"set_glide\",\"track\":\"Bass\"}"
    );
    for past_a_side in [150, -101] {
        let words = refusal("change_track", json!({ "operation": "set_pan", "track": "Hats", "amount": past_a_side }));
        assert!(words.contains("set_pan with track and amount (the pan: a whole number from -100, hard left, to 100, hard right"), "{words}");
    }
}

#[test]
fn change_track_refuses_a_sound_there_is_not_naming_every_sound_and_the_audio_track() {
    let words = refusal("change_track", json!({ "operation": "set_sound", "track": "Synth", "sound": "piano" }));
    assert!(words.starts_with("INVALID_INPUT: there is no sound \"piano\". The sounds are synth (Synth), bass (Bass), sub-bass (Sub bass), "), "{words}");
    assert!(words.ends_with(", drums (Drums), audio (an audio track, which holds no notes)."), "{words}");
}

#[test]
fn change_clip_reads_each_operation_and_refuses_a_clip_that_ends_before_it_starts() {
    assert_eq!(
        asked("change_clip", json!({ "operation": "move", "track": "Synth", "bar": 2, "to_bar": 5, "to_track": " Bass " })),
        json!({ "type": "move", "track": "Synth", "bar": 2, "toBar": 5, "toTrack": "Bass" })
    );
    assert_eq!(
        asked("change_clip", json!({ "operation": "create", "track": "Synth", "start_bar": 3, "end_bar": 3 })),
        json!({ "type": "create", "track": "Synth", "startBar": 3, "endBar": 3, "name": "" })
    );
    let backwards = refusal("change_clip", json!({ "operation": "create", "track": "Synth", "start_bar": 4, "end_bar": 3 }));
    assert!(backwards.starts_with("INVALID_INPUT: change_clip needs operation with what it acts on: split with track (its name) and bar"), "{backwards}");
    assert!(backwards.contains("create with track, start_bar and end_bar (whole numbers from 1, the end not before the start) and name (\"\" for the track's name), or import"));
    assert!(backwards.contains("import with track (an audio track, or \"\" for a new one) and bar (a whole number from 1, where the audio starts). Got "));
}

#[test]
fn change_clip_reads_import_with_an_audio_track_or_none_for_a_new_one_and_no_pick_yet() {
    assert_eq!(
        asked("change_clip", json!({ "operation": "import", "track": " Vocals ", "bar": 5 })),
        json!({ "type": "import", "track": "Vocals", "bar": 5 })
    );
    assert_eq!(asked("change_clip", json!({ "operation": "import", "bar": 1 })), json!({ "type": "import", "track": null, "bar": 1 }));
    assert!(refusal("change_clip", json!({ "operation": "import", "track": "Vocals" })).starts_with("INVALID_INPUT: change_clip needs"));
}

#[test]
fn change_clip_reads_split_rename_delete_loop_and_unloop_by_their_track_and_a_bar_the_clip_plays() {
    let clip = |operation: &str| json!({ "operation": operation, "track": "Synth", "bar": 3 });
    assert_eq!(asked("change_clip", clip("split")), json!({ "type": "split", "track": "Synth", "bar": 3 }));
    assert_eq!(asked("change_clip", clip("delete")), json!({ "type": "delete", "track": "Synth", "bar": 3 }));
    assert_eq!(asked("change_clip", clip("unloop")), json!({ "type": "unloop", "track": "Synth", "bar": 3 }));
    assert_eq!(
        asked("change_clip", json!({ "operation": "rename", "track": "Synth", "bar": 3, "name": " Hook " })),
        json!({ "type": "rename", "track": "Synth", "bar": 3, "name": "Hook" })
    );
    assert_eq!(
        asked("change_clip", json!({ "operation": "loop", "track": "Synth", "bar": 3, "end_bar": 8 })),
        json!({ "type": "loop", "track": "Synth", "bar": 3, "endBar": 8 })
    );
}

#[test]
fn change_clip_reads_duplicate_resize_and_create_with_what_is_left_out_as_not_given() {
    assert_eq!(
        asked("change_clip", json!({ "operation": "duplicate", "track": "Synth", "bar": 3 })),
        json!({ "type": "duplicate", "track": "Synth", "bar": 3, "toBar": null, "toTrack": null })
    );
    assert_eq!(
        asked("change_clip", json!({ "operation": "duplicate", "track": "Synth", "bar": 3, "to_bar": 9, "to_track": " Bass " })),
        json!({ "type": "duplicate", "track": "Synth", "bar": 3, "toBar": 9, "toTrack": "Bass" })
    );
    assert_eq!(
        asked("change_clip", json!({ "operation": "resize", "track": "Synth", "bar": 3, "end_bar": 6 })),
        json!({ "type": "resize", "track": "Synth", "bar": 3, "startBar": null, "endBar": 6 })
    );
    assert_eq!(
        asked("change_clip", json!({ "operation": "create", "track": "Synth", "start_bar": 2, "end_bar": 4, "name": " Hook " })),
        json!({ "type": "create", "track": "Synth", "startBar": 2, "endBar": 4, "name": "Hook" })
    );
}

#[test]
fn change_clip_refuses_an_operation_it_does_not_know_or_one_without_what_it_acts_on() {
    let needs = "INVALID_INPUT: change_clip needs operation with what it acts on: ";
    for fields in [
        json!({ "operation": "stretch", "track": "Synth", "bar": 3 }),
        json!({ "track": "Synth", "bar": 3 }),
        json!({ "operation": "split", "track": "", "bar": 3 }),
        json!({ "operation": "split", "track": "Synth", "bar": 0 }),
        json!({ "operation": "rename", "track": "Synth", "bar": 3, "name": "" }),
        json!({ "operation": "move", "track": "Synth", "bar": 3, "to_bar": 0 }),
        json!({ "operation": "loop", "track": "Synth", "bar": 3, "end_bar": 0 }),
        json!({ "operation": "create", "track": "", "start_bar": 2, "end_bar": 4 }),
        json!({ "operation": "create", "track": "Synth", "start_bar": 0, "end_bar": 4 }),
    ] {
        let words = refusal("change_clip", fields.clone());
        assert!(words.starts_with(needs), "{fields}: {words}");
        assert!(words.ends_with(&format!("Got {fields}")), "{fields}: {words}");
    }
}

#[test]
fn mix_track_needs_a_track_and_something_to_change() {
    assert_eq!(
        asked("mix_track", json!({ "track": "Bass", "muted": true, "volume": 80 })),
        json!({ "track": "Bass", "muted": true, "soloed": null, "volumePercent": 80 })
    );
    assert_eq!(
        refusal("mix_track", json!({ "track": "Bass" })),
        "INVALID_INPUT: mix_track needs track (its name) and at least one of muted (\"on\" or \"off\"), soloed (\"on\" or \"off\") and volume \
(a whole number from 0 to 100); \"unchanged\" leaves a switch as it is, and -1 the volume. Got {\"track\":\"Bass\"}"
    );
}

#[test]
fn set_view_reads_what_to_show_and_select() {
    assert_eq!(
        asked("set_view", json!({ "grid": "1/16", "select": "bars", "select_start_bar": 2, "select_end_bar": 3, "select_pitches": "C4, kick" })),
        json!({
            "track": null, "gridTicks": 240, "bars": null,
            "select": { "startBar": 2, "endBar": 3, "startBeat": null, "endBeat": null, "pitches": "C4, kick", "how": "replace" }, "recordInput": null, "keySnap": null, "metronome": null, "countIn": null, "recordSnap": null, "clipsShown": null, "soundMenus": null,
            "clickVolume": null, "clickPitch": null, "clickLength": null, "panKnobs": null, "behindSwitches": null, "theme": null, "colours": null, "toolbarHidden": null, "strip": null, "trackListWidth": null, "chatWidth": null, "songMapHeight": null, "layout": null, "layoutAction": null
        })
    );
    assert_eq!(asked("set_view", json!({ "colours": " Sunset " }))["colours"], json!("Sunset"));
    assert_eq!(asked("set_view", json!({ "colours": "saw-theme:1:88:55:-20:25:100:255:n Red pen" }))["colours"], json!("saw-theme:1:88:55:-20:25:100:255:n Red pen"));
    assert_eq!(asked("set_view", json!({ "clips_strip": true }))["clipsShown"], json!(true));
    assert_eq!(asked("set_view", json!({ "clips_strip": false }))["clipsShown"], json!(false));
    assert_eq!(asked("set_view", json!({ "sound_menus": true }))["soundMenus"], json!(true));
    assert_eq!(asked("set_view", json!({ "sound_menus": false }))["soundMenus"], json!(false));
    assert_eq!(asked("set_view", json!({ "click_volume": 0 }))["clickVolume"], json!(0));
    assert_eq!(asked("set_view", json!({ "click_volume": 100 }))["clickVolume"], json!(100));
    assert_eq!(asked("set_view", json!({ "click_pitch": "-12" }))["clickPitch"], json!(-12));
    assert_eq!(asked("set_view", json!({ "click_pitch": " 0 " }))["clickPitch"], json!(0));
    assert_eq!(asked("set_view", json!({ "click_pitch": 12 }))["clickPitch"], json!(12));
    assert_eq!(asked("set_view", json!({ "click_length": 10 }))["clickLength"], json!(10));
    assert_eq!(asked("set_view", json!({ "click_length": 100 }))["clickLength"], json!(100));
    assert_eq!(asked("set_view", json!({ "pan_knobs": false }))["panKnobs"], json!(false));
    assert_eq!(asked("set_view", json!({ "notes_behind_switches": false }))["behindSwitches"], json!(false));
    for theme in ["system", "light", "dark"] {
        assert_eq!(asked("set_view", json!({ "theme": theme }))["theme"], json!(theme));
    }
    assert_eq!(asked("set_view", json!({ "toolbar_hidden": ["tempo", "cycle"] }))["toolbarHidden"], json!(["tempo", "cycle"]));
    assert_eq!(asked("set_view", json!({ "toolbar_hidden": [] }))["toolbarHidden"], json!([]));
    assert_eq!(asked("set_view", json!({ "strip": ["lens", "chat", "settings"] }))["strip"], json!(["lens", "chat", "settings"]));
    assert_eq!(asked("set_view", json!({ "strip": [] }))["strip"], json!([]));
    assert_eq!(asked("set_view", json!({ "track_list_width": 200 }))["trackListWidth"], json!(200));
    assert_eq!(asked("set_view", json!({ "track_list_width": 480, "chat_width": 600 }))["chatWidth"], json!(600));
    assert_eq!(asked("set_view", json!({ "chat_width": 280 }))["chatWidth"], json!(280));
    assert_eq!(asked("set_view", json!({ "song_map_height": 56 }))["songMapHeight"], json!(56));
    assert_eq!(asked("set_view", json!({ "song_map_height": 360 }))["songMapHeight"], json!(360));
    assert_eq!(asked("set_view", json!({ "layout": " Mixing " }))["layout"], json!("Mixing"));
    for action in ["save", "update", "delete"] {
        assert_eq!(asked("set_view", json!({ "layout": "Mix", "layout_action": action }))["layoutAction"], json!(action));
    }
    assert_eq!(asked("set_view", json!({ "select": "clip", "select_start_bar": 4 }))["select"], json!({ "clipAtBar": 4 }));
    assert_eq!(asked("set_view", json!({ "select": "notes", "select_notes": "1.1.000 C4" }))["select"], json!({ "namedNotes": "1.1.000 C4", "how": "replace" }));
    assert_eq!(asked("set_view", json!({ "select": "none" }))["select"], json!("none"));
}

#[test]
fn set_view_reads_adding_to_the_selection_or_taking_out_of_it_with_replace_when_not_in_use() {
    assert_eq!(
        asked("set_view", json!({ "select": "notes", "select_notes": "1.1.000 C4", "select_how": "add" }))["select"],
        json!({ "namedNotes": "1.1.000 C4", "how": "add" })
    );
    assert_eq!(
        asked("set_view", json!({ "select": "bars", "select_start_bar": 2, "select_end_bar": 2, "select_how": "remove" }))["select"],
        json!({ "startBar": 2, "endBar": 2, "startBeat": null, "endBeat": null, "pitches": "", "how": "remove" })
    );
    assert_eq!(
        asked("set_view", json!({ "select": "notes", "select_notes": "1.1.000 C4", "select_how": "replace" }))["select"],
        json!({ "namedNotes": "1.1.000 C4", "how": "replace" })
    );
}

#[test]
fn set_view_reads_the_beats_of_a_selection_in_bars_with_none_for_the_whole_bar() {
    assert_eq!(
        asked("set_view", json!({ "select": "bars", "select_start_bar": 4, "select_end_bar": 4, "select_start_beat": 4, "select_end_beat": 4 }))["select"],
        json!({ "startBar": 4, "endBar": 4, "startBeat": 4, "endBeat": 4, "pitches": "", "how": "replace" })
    );
    assert_eq!(
        asked("set_view", json!({ "select": "bars", "select_start_bar": 7, "select_end_bar": 8, "select_start_beat": 3 }))["select"],
        json!({ "startBar": 7, "endBar": 8, "startBeat": 3, "endBeat": null, "pitches": "", "how": "replace" })
    );
}

#[test]
fn set_view_refuses_asking_for_nothing_or_fields_that_do_not_go_together() {
    let words = "INVALID_INPUT: set_view takes at least one of track (a track's name, or empty to leave it), grid (1/4, 1/8, 1/16, 1/32, or \"unchanged\"), \
show_start_bar with show_end_bar (whole numbers from 1 in order, or both 0), select (\"unchanged\", \"none\", \"bars\" with select_start_bar and select_end_bar, \
and select_pitches naming the pitches or pads to keep to, separated by commas, or \"\" for every pitch; \"clip\" with select_start_bar alone; or \"notes\" with \
select_notes naming them, one per line; select_how is \"replace\" to make those notes the selection, or with \"bars\" or \"notes\" \"add\" to add them to it or \"remove\" to take them out of it, and \"replace\" otherwise; select_pitches is \"\" unless select is \"bars\"; with \"bars\", select_start_beat and select_end_beat \
are the first beat of the first bar and the last beat of the last bar, whole numbers from 1, or 0 for the whole bar, and are 0 otherwise), record_input (\"keys\", \"voice\", or \"unchanged\"), key_snap \
(\"on\", \"off\", or \"unchanged\"), metronome (\"on\", \"off\", or \"unchanged\"), count_in (\"on\", \"off\", or \"unchanged\"), record_snap (\"on\", \"off\", or \"unchanged\"), clips_strip (\"on\", \"off\", or \"unchanged\"), sound_menus (\"on\", \"off\", or \"unchanged\"), \
click_volume (a whole number from 0 to 100, or -1), click_pitch (a whole number of semitones from -12 to 12, or \"unchanged\"), click_length (a whole number of milliseconds from 10 to 100, or 0), \
pan_knobs (\"on\", \"off\", or \"unchanged\"), notes_behind_switches (\"on\", \"off\", or \"unchanged\"), \
theme (\"system\", \"light\", \"dark\", or \"unchanged\"), colours (a colour theme's name, or a saw-theme: line and a name for it, or empty to leave it), toolbar_hidden (every toolbar control to hide, from \"cycle\", \"metronome\", \"count_in\", \"record_input\", \
\"key_snap\", \"record_snap\", \"pencil\", \"fit\", \"grid\", \"key\", \"meter\", \"bars\", \"tempo\", \"selection\", \"midi_keyboard\"; [] to show them all, or [\"unchanged\"]), \
strip (the icons on the strip, in order, each once, from \"chat\", \"lyrics\", \"lens\", \"teachSounds\", \"settings\"; [] for none, or [\"unchanged\"]), \
track_list_width (the track list's width, a whole number of pixels from 200 to 480, or 0), chat_width (the chat's width, a whole number of pixels from 280 to 600, or 0), \
song_map_height (the song map's most height, a whole number of pixels from 56 to 360, or 0), \
layout (\"Write\" or \"Mix\", SAW's own, or a saved layout's name, or empty to leave it) and layout_action (\"apply\" to apply that layout, or with a name \"save\" to save the layout in the window under it, \"update\" to make that saved layout the one in the window, or \"delete\" to delete it). Got ";
    for fields in [
        json!({}),
        json!({ "show_start_bar": 3, "show_end_bar": 2 }),
        json!({ "select": "clip", "select_start_bar": 1, "select_end_bar": 2 }),
        json!({ "select": "clip", "select_start_bar": 1, "select_how": "add" }),
        json!({ "select": "none", "select_how": "remove" }),
        json!({ "select": "notes", "select_notes": "1.1.000 C4", "select_how": "toggle" }),
        json!({ "select": "none", "select_pitches": "C4" }),
        json!({ "select": "none", "select_start_beat": 4 }),
        json!({ "select": "clip", "select_start_bar": 1, "select_end_beat": 2 }),
        json!({ "select": "notes", "select_notes": "1.1.000 C4", "select_start_beat": 1 }),
        json!({ "select_end_beat": 2 }),
        json!({ "select": "bars", "select_start_bar": 1, "select_end_bar": 1, "select_start_beat": -1 }),
        json!({ "click_volume": 101 }),
        json!({ "click_pitch": "13" }),
        json!({ "click_pitch": "-13" }),
        json!({ "click_pitch": "a fourth" }),
        json!({ "click_pitch": 2.5 }),
        json!({ "click_length": 9 }),
        json!({ "click_length": 101 }),
        json!({ "pan_knobs": "hidden" }),
        json!({ "theme": "purple" }),
        json!({ "toolbar_hidden": ["play"] }),
        json!({ "toolbar_hidden": ["tempo", "unchanged"] }),
        json!({ "toolbar_hidden": "tempo" }),
        json!({ "strip": ["mixer"] }),
        json!({ "strip": ["lens", "lens"] }),
        json!({ "strip": ["chat", "unchanged"] }),
        json!({ "strip": "lens" }),
        json!({ "track_list_width": 199 }),
        json!({ "track_list_width": 481 }),
        json!({ "chat_width": 279 }),
        json!({ "chat_width": 601 }),
        json!({ "chat_width": "wide" }),
        json!({ "song_map_height": 55 }),
        json!({ "song_map_height": 361 }),
        json!({ "layout": 3 }),
        json!({ "layout_action": "delete" }),
        json!({ "layout": "Mix", "layout_action": "rename" }),
    ] {
        assert_eq!(refusal("set_view", fields.clone()), format!("{words}{fields}"));
    }
}

#[test]
fn set_notes_behind_takes_the_switch_for_all_or_a_tracks_own_two() {
    assert_eq!(
        asked("set_notes_behind", json!({ "track": "Bass", "on_others": false })),
        json!({ "behindAll": null, "behindTrack": "Bass", "onOthers": false, "othersHere": null })
    );
    assert_eq!(
        refusal("set_notes_behind", json!({ "all": true, "track": "Bass" })),
        "INVALID_INPUT: set_notes_behind needs at least one of all (\"on\" or \"off\"), or track (its name) with on_others and others_here \
(\"on\", \"off\", or \"unchanged\" to leave one). Got {\"all\":true,\"track\":\"Bass\"}"
    );
}

#[test]
fn set_aside_proposals_lists_them_or_brings_one_back() {
    assert_eq!(asked("set_aside_proposals", json!({ "operation": "list" })), json!({ "operation": "list" }));
    assert_eq!(asked("set_aside_proposals", json!({ "operation": "bring_back", "proposal": 3 })), json!({ "operation": "bring_back", "proposal": 3 }));
    assert_eq!(
        refusal("set_aside_proposals", json!({ "operation": "list", "proposal": 3 })),
        "INVALID_INPUT: set_aside_proposals needs operation \"list\" with proposal 0, or \"bring_back\" with proposal (the number \"list\" gives, \
a whole number from 1). Got {\"operation\":\"list\",\"proposal\":3}"
    );
}

#[test]
fn pick_variation_needs_a_variation_and_takes_no_track_as_every_track() {
    assert_eq!(asked("pick_variation", json!({ "variation": " B " })), json!({ "track": "", "variation": "B" }));
    assert_eq!(
        refusal("pick_variation", json!({ "track": "Bass", "variation": " " })),
        "INVALID_INPUT: pick_variation needs variation (the label of one of the open proposal's variations) and track \
(the name of a track the proposal changes, or \"\" to pick it for every track). Got {\"track\":\"Bass\",\"variation\":\" \"}"
    );
}

#[test]
fn transform_notes_refuses_a_whole_number_at_either_end_of_what_json_holds_for_every_operation_that_takes_one() {
    for (operation, field) in [("move", "count"), ("change_length", "count"), ("set_length", "count"), ("shift_pad", "count"), ("transpose", "semitones"), ("change_velocity", "velocity")] {
        for number in [i64::MIN, i64::MIN + 1, i64::MAX] {
            let mut fields = json!({ "target": "selection", "operations": [{ "operation": operation, "step": "1/16" }], "summary": "x" });
            fields["operations"][0][field] = json!(number);
            let refused = std::panic::catch_unwind(|| refusal("transform_notes", fields));
            assert!(refused.as_ref().is_ok_and(|said| said.starts_with("INVALID_INPUT: transform_notes needs")), "{operation} {field} {number}: {refused:?}");
        }
    }
}

#[test]
fn transform_notes_reads_its_largest_count_at_its_coarsest_step_a_quarter_note_and_refuses_one_more() {
    assert_eq!(Grid::ALL.map(Grid::ticks).into_iter().max(), Some(960));
    let on = |operation: &str, count: i64| json!({ "target": "selection", "operations": [{ "operation": operation, "step": "1/4", "count": count }], "summary": "x" });
    for (operation, counts) in [("move", &[-32_000, 32_000][..]), ("change_length", &[-32_000, 32_000]), ("set_length", &[32_000])] {
        for &count in counts {
            let ticks = asked("transform_notes", on(operation, count))["transforms"][0]["ticks"].clone();
            assert_eq!(ticks, json!(count.signum() * 30_720_000), "{operation} {count}");
            let one_more = count + count.signum();
            assert!(refusal("transform_notes", on(operation, one_more)).starts_with("INVALID_INPUT: transform_notes needs"), "{operation} {one_more}");
        }
    }
}

#[test]
fn each_transform_asked_for_becomes_the_cores_transform_of_the_same_name_and_amount() {
    let pairs = [
        (TransformAsked::Transpose { semitones: -3 }, Transform::Transpose { semitones: -3 }),
        (TransformAsked::Quantise { step_ticks: 240 }, Transform::Quantise { step_ticks: 240 }),
        (TransformAsked::Swing { step_ticks: 480, percent: 60 }, Transform::Swing { step_ticks: 480, percent: 60 }),
        (TransformAsked::SnapEnds { step_ticks: 480 }, Transform::SnapEnds { step_ticks: 480 }),
        (TransformAsked::SetVelocity { velocity: 90 }, Transform::SetVelocity { velocity: 90 }),
        (TransformAsked::ScaleVelocity { percent: 120 }, Transform::ScaleVelocity { percent: 120 }),
        (TransformAsked::ChangeVelocity { amount: -10 }, Transform::ChangeVelocity { amount: -10 }),
        (TransformAsked::Move { ticks: -960 }, Transform::Move { ticks: -960 }),
        (TransformAsked::SetLength { ticks: 120 }, Transform::SetLength { ticks: 120 }),
        (TransformAsked::ChangeLength { ticks: 60 }, Transform::ChangeLength { ticks: 60 }),
        (TransformAsked::ScaleLength { percent: 50 }, Transform::ScaleLength { percent: 50 }),
        (TransformAsked::ShiftPad { pads: 2 }, Transform::ShiftPad { pads: 2 }),
    ];
    for (asked, transform) in pairs {
        assert_eq!(Transform::from(asked), transform, "{asked:?}");
    }
}

#[test]
fn a_clip_or_track_change_trims_the_spaces_round_its_track_as_it_does_round_to_track() {
    assert_eq!(
        asked("change_clip", json!({ "operation": "move", "track": " Synth ", "bar": 2, "to_bar": 5, "to_track": " Bass " })),
        json!({ "type": "move", "track": "Synth", "bar": 2, "toBar": 5, "toTrack": "Bass" })
    );
    assert_eq!(asked("change_track", json!({ "operation": "delete", "track": " Bass " })), json!({ "type": "delete", "track": "Bass" }));
}

#[test]
fn the_transform_operations_the_core_reads_are_the_ones_listed_in_their_order() {
    let read: Vec<String> = notes::OPERATIONS.iter().map(|operation| operation.name.to_string()).collect();
    assert_eq!(read, operations_of("transform_notes"));
}

#[test]
fn copy_bars_reads_to_track_as_the_track_the_copies_go_on_and_left_out_as_the_same_track() {
    let copy = json!({ "track": "Bass", "from_start_bar": 1, "from_end_bar": 4, "to_start_bar": 1, "times": 1, "on_top": false, "summary": "The bass line on the synth too." });
    let mut to_the_synth = copy.clone();
    to_the_synth["to_track"] = json!(" Synth ");

    assert_eq!(asked("copy_bars", to_the_synth)["toTrack"], json!("Synth"));
    assert_eq!(asked("copy_bars", copy)["toTrack"], Value::Null);
}

#[test]
fn copy_bars_refuses_to_track_with_every_track_in_its_own_words() {
    let every_track = json!({ "every_track": true, "to_track": "Synth", "from_start_bar": 1, "from_end_bar": 4, "to_start_bar": 5, "times": 1, "on_top": false, "summary": "Again." });

    assert!(refusal("copy_bars", every_track).starts_with(
        "INVALID_INPUT: copy_bars with every_track true copies each track onto itself, so to_track is \"\". To copy one \
track's bars to another track, give track and to_track with every_track false. Got "
    ));
}

#[test]
fn copy_bars_reads_to_track_with_the_selection_as_the_track_its_copies_go_on() {
    let selection = json!({ "source": "selection", "to_track": " Toms ", "to_start_bar": 5, "times": 1, "on_top": true, "summary": "The fill on the toms too." });

    assert_eq!(asked("copy_bars", selection)["toTrack"], json!("Toms"));
}

#[test]
fn change_track_reads_set_plugin_with_the_id_as_given_and_clear_plugin() {
    let plugin_whose_maker_ends_in_a_space = "au:aumu:Smpl:ACM ";
    assert_eq!(
        asked("change_track", json!({ "operation": "set_plugin", "track": "Keys", "plugin": plugin_whose_maker_ends_in_a_space })),
        json!({ "type": "setPlugin", "track": "Keys", "plugin": plugin_whose_maker_ends_in_a_space })
    );
    assert_eq!(asked("change_track", json!({ "operation": "clear_plugin", "track": "Keys" })), json!({ "type": "clearPlugin", "track": "Keys" }));
    let words = refusal("change_track", json!({ "operation": "set_plugin", "track": "Keys" }));
    assert!(words.contains("set_plugin with track and plugin (the id of an instrument plugin SAW has found)"), "{words}");
}

#[test]
fn change_track_reads_move_with_its_place_counted_from_one() {
    assert_eq!(
        asked("change_track", json!({ "operation": "move", "track": "Pad", "amount": 1 })),
        json!({ "type": "move", "track": "Pad", "place": 0 })
    );
    for not_a_place in [json!(0), json!(-1), json!(1.5), json!(null)] {
        let words = refusal("change_track", json!({ "operation": "move", "track": "Pad", "amount": not_a_place }));
        assert!(words.contains("move with track and amount (the place to move it to among the tracks, from 1 at the top)"), "{words}");
    }
}

#[test]
fn change_track_reads_add_effect_with_the_id_as_given_and_remove_effect_with_its_place_counted_from_one() {
    let effect_whose_maker_ends_in_a_space = "au:aufx:Echo:ACM ";
    assert_eq!(
        asked("change_track", json!({ "operation": "add_effect", "track": "Keys", "plugin": effect_whose_maker_ends_in_a_space })),
        json!({ "type": "addEffect", "track": "Keys", "plugin": effect_whose_maker_ends_in_a_space })
    );
    assert_eq!(
        asked("change_track", json!({ "operation": "remove_effect", "track": "Keys", "amount": 2 })),
        json!({ "type": "removeEffect", "track": "Keys", "place": 1 })
    );
    for not_a_place in [json!(0), json!(-1), json!(1.5), json!(null)] {
        let words = refusal("change_track", json!({ "operation": "remove_effect", "track": "Keys", "amount": not_a_place }));
        assert!(words.contains("remove_effect with track (\"\" for the master) and amount (the effect's place among its effects, from 1)"), "{words}");
    }
    let words = refusal("change_track", json!({ "operation": "add_effect", "track": "Keys" }));
    assert!(words.contains("add_effect with track (\"\" for the master) and plugin (the id of an effect plugin SAW has found)"), "{words}");
}

#[test]
fn change_track_reads_move_effect_with_its_place_counted_from_one_and_the_track_to_move_it_onto_as_name() {
    assert_eq!(
        asked("change_track", json!({ "operation": "move_effect", "track": "Keys", "amount": 2, "name": "Bass" })),
        json!({ "type": "moveEffect", "track": "Keys", "place": 1, "to": "Bass" })
    );
    let words = refusal("change_track", json!({ "operation": "move_effect", "track": "Keys", "amount": 0, "name": "Bass" }));
    assert!(words.contains(MOVE_EFFECT_NEEDS), "{words}");
}

const MOVE_EFFECT_NEEDS: &str = "move_effect with track (\"\" for the master), amount (the effect's place among its effects, from 1) and name (the track to move it onto, last among its effects, or \"\" for the master)";

#[test]
fn change_track_reads_an_empty_or_left_out_track_as_the_master_for_the_effect_operations() {
    for master in [json!({ "track": "" }), json!({ "track": "  " }), json!({})] {
        let with = |operation: serde_json::Value| {
            let mut fields = master.clone();
            fields.as_object_mut().unwrap().extend(operation.as_object().unwrap().clone());
            asked("change_track", fields)
        };
        assert_eq!(with(json!({ "operation": "add_effect", "plugin": "au:aufx:Echo:ACME" })), json!({ "type": "addEffect", "track": "", "plugin": "au:aufx:Echo:ACME" }));
        assert_eq!(with(json!({ "operation": "remove_effect", "amount": 2 })), json!({ "type": "removeEffect", "track": "", "place": 1 }));
        assert_eq!(with(json!({ "operation": "effect_off", "amount": 1 })), json!({ "type": "switchEffect", "track": "", "place": 0, "on": false }));
        assert_eq!(with(json!({ "operation": "effect_on", "amount": 1 })), json!({ "type": "switchEffect", "track": "", "place": 0, "on": true }));
        assert_eq!(with(json!({ "operation": "move_effect", "amount": 1, "name": "" })), json!({ "type": "moveEffect", "track": "", "place": 0, "to": "" }));
    }
    assert_eq!(
        asked("change_track", json!({ "operation": "move_effect", "track": "Keys", "amount": 1 })),
        json!({ "type": "moveEffect", "track": "Keys", "place": 0, "to": "" })
    );
}

#[test]
fn change_track_still_needs_a_track_for_the_operations_that_are_not_about_effects() {
    for operation in ["set_plugin", "clear_plugin", "set_pan", "rename"] {
        let fields = json!({ "operation": operation, "track": "", "name": "Low", "amount": 1, "plugin": "au:aumu:Smpl:ACME", "controls": "Cutoff 1200" });
        assert!(refusal("change_track", fields).starts_with("INVALID_INPUT: change_track needs operation"), "{operation}");
    }
}

#[test]
fn set_plugin_controls_with_track_empty_or_left_out_acts_on_the_master() {
    for track in [json!(""), json!(null)] {
        assert_eq!(
            asked("change_track", json!({ "operation": "set_plugin_controls", "track": track, "amount": 1, "controls": "Threshold -20" })),
            json!({ "type": "setPluginControls", "track": "", "place": 1, "controls": "Threshold -20" })
        );
    }
}

#[test]
fn change_track_reads_effect_off_and_effect_on_with_the_place_counted_from_one() {
    assert_eq!(
        asked("change_track", json!({ "operation": "effect_off", "track": "Keys", "amount": 2 })),
        json!({ "type": "switchEffect", "track": "Keys", "place": 1, "on": false })
    );
    assert_eq!(
        asked("change_track", json!({ "operation": "effect_on", "track": "Keys", "amount": 1 })),
        json!({ "type": "switchEffect", "track": "Keys", "place": 0, "on": true })
    );
    let words = refusal("change_track", json!({ "operation": "effect_off", "track": "Keys", "amount": 0 }));
    assert!(words.contains("effect_off or effect_on with track (\"\" for the master) and amount (the effect's place among its effects, from 1)"), "{words}");
}

#[test]
fn put_words_on_notes_reads_words_for_bars_or_the_selection() {
    assert_eq!(
        asked("put_words_on_notes", json!({ "target": "bars", "track": "Vocal", "start_bar": 1, "end_bar": 4, "words": "twinkle twinkle\nlittle star", "summary": "The verse's words." })),
        json!({ "target": "bars", "track": "Vocal", "startBar": 1, "endBar": 4, "words": "twinkle twinkle\nlittle star", "summary": "The verse's words." })
    );
    assert_eq!(
        asked("put_words_on_notes", json!({ "target": "selection", "words": "how I wonder", "summary": "Words on the run." })),
        json!({ "target": "selection", "words": "how I wonder", "summary": "Words on the run." })
    );
}

#[test]
fn put_words_on_notes_refuses_a_track_with_the_selection() {
    let refused = refusal("put_words_on_notes", json!({ "target": "selection", "track": "Vocal", "words": "la", "summary": "La." }));

    assert!(refused.starts_with("INVALID_INPUT: put_words_on_notes needs target"), "{refused}");
}

#[test]
fn a_change_track_operation_is_about_plugins_exactly_when_the_plugin_operations_list_it() {
    let mut listed: Vec<&str> = operations_of("change_track").iter().map(String::as_str).filter(|operation| PLUGIN_OPERATIONS.contains(operation)).collect();
    let mut plugin_operations = PLUGIN_OPERATIONS.to_vec();
    listed.sort_unstable();
    plugin_operations.sort_unstable();
    assert_eq!(listed, plugin_operations, "every plugin operation is one change_track lists");
    for operation in operations_of("change_track") {
        let fields = json!({
            "operation": operation, "track": "Bass", "name": "Low", "sound": "bass", "amount": 1, "plugin": "au:aumu:Smpl:ACME",
            "setting": "volume", "points": [{ "at": "1", "value": 0 }], "sound_settings": "Attack 10", "controls": "Cutoff 1200",
        });
        let change = change_track(Fields::of(&fields), &fields.to_string()).unwrap_or_else(|refused| panic!("{operation} was refused: {refused}"));
        assert_eq!(change.is_about_plugins(), PLUGIN_OPERATIONS.contains(&operation.as_str()), "{operation}");
    }
}

#[test]
fn swing_is_asked_with_a_step_and_a_percent_and_the_core_judges_which_it_can_swing() {
    let swing = |step: &str, percent: i64| json!({ "target": "selection", "operations": [{ "operation": "swing", "step": step, "percent": percent }], "summary": "The hats swing." });

    assert_eq!(asked("transform_notes", swing("1/8", 60))["transforms"][0], json!({ "type": "swing", "stepTicks": 480, "percent": 60 }));
    assert_eq!(asked("transform_notes", swing("1/4", 80))["transforms"][0], json!({ "type": "swing", "stepTicks": 960, "percent": 80 }));
    assert!(refusal("transform_notes", swing("1/8", -1)).starts_with("INVALID_INPUT: transform_notes needs"));
}

#[test]
fn an_outside_apps_blank_leaves_a_field_the_table_can_leave_and_keeps_any_other() {
    let sent = json!({ "track": "Synth", "muted": " ", "volume": -1 });
    let write = json!({ "track": "Synth", "start_bar": 1, "end_bar": 1, "notes": "" });

    assert_eq!(super::fields_read_for_an_outside_app("mix_track", &sent), json!({ "track": "Synth", "muted": null, "soloed": null, "volume": null }));
    assert_eq!(super::fields_read_for_an_outside_app("write_notes", &write)["notes"], json!(""));
}
