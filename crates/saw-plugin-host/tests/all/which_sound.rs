use saw_plugin_host::which_sound::{Attempt, Findings, Look, Outcome, Tried, another_value, looks_like_a_sound_selector, names_the_sound, parameters_moved, readable_text, report, text_change};
use saw_plugin_host::{Found, Parameter, PluginKind, Preset};

fn parameter(id: u32, name: &str, value: f32, value_names: &[&str]) -> Parameter {
    let most = if value_names.is_empty() { 1.0 } else { value_names.len() as f32 - 1.0 };
    Parameter { id, name: name.to_string(), value, least: 0.0, most, unit: String::new(), writable: true, logarithmic: false, can_ramp: false, value_names: value_names.iter().map(ToString::to_string).collect() }
}

fn texts(pieces: &[&str]) -> Vec<String> {
    pieces.iter().map(ToString::to_string).collect()
}

fn utf16(text: &str, high_first: bool) -> Vec<u8> {
    text.encode_utf16().flat_map(|unit| if high_first { unit.to_be_bytes() } else { unit.to_le_bytes() }).collect()
}

#[test]
fn readable_text_is_runs_of_four_or_more_printable_characters_among_the_bytes() {
    let state = [b"bplist00\x01\x02Rhodes Mk I\xff\x00abc\x07".as_slice()].concat();
    assert_eq!(readable_text(&state), texts(&["bplist00", "Rhodes Mk I"]));
}

fn binary_property_list(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = b"bplist00".to_vec();
    let mut offsets = Vec::new();
    for object in objects {
        offsets.push(u8::try_from(bytes.len()).expect("a small list"));
        bytes.extend(object);
    }
    let table_at = bytes.len() as u64;
    bytes.extend(offsets);
    bytes.extend([0; 6]);
    bytes.extend([1, 1]);
    bytes.extend((objects.len() as u64).to_be_bytes());
    bytes.extend(0_u64.to_be_bytes());
    bytes.extend(table_at.to_be_bytes());
    bytes
}

#[test]
fn readable_text_in_a_binary_property_list_is_its_strings_whole_and_the_text_inside_its_data() {
    let state = binary_property_list(&[
        [b"\x54".as_slice(), b"name"].concat(),
        [b"\x5f\x10\x0f".as_slice(), b"Fast and Smooth"].concat(),
        [vec![0x60 | 5], utf16("Wurli", true)].concat(),
        [b"\x49".as_slice(), b"\x00\x01Rhodes\x02"].concat(),
    ]);
    assert_eq!(readable_text(&state), texts(&["name", "Fast and Smooth", "Wurli", "Rhodes"]));
}

#[test]
fn readable_text_splits_at_the_marks_that_wrap_a_name_in_xml_or_key_value_text() {
    let state = br#"<PROGRAM name="Rhodes" path="/Library/IK/EP.smp"/>"#;
    assert_eq!(readable_text(state), texts(&["PROGRAM name", "Rhodes", "path", "/Library/IK/EP.smp"]));
}

#[test]
fn readable_text_finds_letters_beyond_ascii_written_as_utf8() {
    assert_eq!(readable_text("\u{1}Électrique\u{1}".as_bytes()), texts(&["Électrique"]));
}

#[test]
fn readable_text_finds_two_byte_text_in_either_byte_order() {
    assert_eq!(readable_text(&[vec![0xff], utf16("Wurli 200", true), vec![0xff]].concat()), texts(&["Wurli 200"]));
    assert_eq!(readable_text(&[vec![0xff], utf16("Wurli 200", false), vec![0xff]].concat()), texts(&["Wurli 200"]));
}

#[test]
fn the_text_change_says_which_pieces_went_and_which_came_counting_repeats() {
    let change = text_change(&texts(&["name", "Rhodes", "name", "level"]), &texts(&["name", "Wurli", "level", "level"]));
    assert_eq!(change.went, texts(&["Rhodes", "name"]));
    assert_eq!(change.came, texts(&["Wurli", "level"]));
}

#[test]
fn a_typed_name_is_found_in_the_text_ignoring_case_and_an_empty_one_never_is() {
    let pieces = texts(&["/Library/IK/Wurli 200.smp"]);
    assert!(names_the_sound(&pieces, "wurli 200"));
    assert!(!names_the_sound(&pieces, "Rhodes"));
    assert!(!names_the_sound(&pieces, "  "));
}

#[test]
fn a_parameter_looks_like_a_sound_selector_by_its_name() {
    for name in ["Program", "Preset Select", "Patch", "Sound", "Instrument", "Bank", "Snapshot"] {
        assert!(looks_like_a_sound_selector(&parameter(0, name, 0.0, &[])), "{name}");
    }
    assert!(!looks_like_a_sound_selector(&parameter(0, "Cutoff", 0.0, &[])));
}

#[test]
fn another_value_is_the_next_named_one_or_the_other_end_of_the_range() {
    assert_eq!(another_value(&parameter(0, "Program", 1.0, &["Rhodes", "Wurli", "Clav"])), 2.0);
    assert_eq!(another_value(&parameter(0, "Program", 2.0, &["Rhodes", "Wurli", "Clav"])), 0.0);
    assert_eq!(another_value(&parameter(0, "Program", 1.0e30, &["Rhodes", "Wurli", "Clav"])), 0.0);
    assert_eq!(another_value(&parameter(0, "Cutoff", 0.4, &[])), 0.0);
    assert_eq!(another_value(&parameter(0, "Cutoff", 0.0, &[])), 1.0);
}

#[test]
fn the_parameters_a_pick_moved_are_those_whose_value_changed() {
    let before = [parameter(0, "Program", 0.0, &[]), parameter(1, "Cutoff", 0.5, &[])];
    let after = [parameter(0, "Program", 1.0, &[]), parameter(1, "Cutoff", 0.5, &[])];
    let moved = parameters_moved(&before, &after);
    assert_eq!(moved.len(), 1);
    assert_eq!((moved[0].name.as_str(), moved[0].before, moved[0].after), ("Program", 0.0, 1.0));
}

fn found() -> Found {
    Found { id: "au:aumu:syn2:mkr1".to_string(), name: "Synth 2".to_string(), maker: "Maker".to_string(), kind: PluginKind::Instrument, declared: vec![] }
}

fn look(state: &[u8], program: f32, present: &str) -> Look {
    Look { state: state.to_vec(), parameters: vec![parameter(0, "Program", program, &["Rhodes", "Wurli"]), parameter(1, "Cutoff", 0.5, &[])], present: Some(Preset { number: 0, name: present.to_string() }) }
}

#[test]
fn the_report_answers_each_of_the_three_places_with_names_changes_and_yes_or_no() {
    let findings = Findings {
        found: found(),
        before: look(br#"sound="Rhodes""#, 0.0, "Untitled"),
        after: look(br#"sound="Wurli""#, 1.0, "Untitled"),
        typed: "wurli".to_string(),
        attempts: vec![
            Attempt { tried: Tried::PutBack, outcome: Ok(Outcome { state_changed: false, present: None, came: Vec::new() }) },
            Attempt { tried: Tried::Parameter { name: "Program".to_string(), value: 0.0 }, outcome: Ok(Outcome { state_changed: true, present: None, came: texts(&["Rhodes"]) }) },
            Attempt { tried: Tried::Program(0), outcome: Ok(Outcome { state_changed: false, present: None, came: Vec::new() }) },
            Attempt { tried: Tried::Program(1), outcome: Err("this plugin takes no program change".to_string()) },
        ],
    };
    assert_eq!(
        report(&findings),
        "Synth 2 by Maker (au:aumu:syn2:mkr1), an instrument\n\
         \n\
         1. The saved state's readable text\n\
         \x20 Before your pick: 14 bytes, 2 pieces of text\n\
         \x20 After your pick: 13 bytes, 2 pieces of text\n\
         \x20 Saved state changed: yes\n\
         \x20 Text that went: \"Rhodes\"\n\
         \x20 Text that came: \"Wurli\"\n\
         \x20 The name you typed, \"wurli\", is in the saved state: yes (before your pick: no)\n\
         \x20 Present preset before: 0  Untitled\n\
         \x20 Present preset after: 0  Untitled\n\
         \x20 Your sound put back, nothing else done: saved state changed: no; present preset now: none reported; text that came: none\n\
         \n\
         2. The plugin's parameters: 2\n\
         \x20 Look like a sound selector: 1\n\
         \x20   0  Program = 1 (Rhodes, Wurli)\n\
         \x20 Changed by your pick: 1\n\
         \x20   Program: 0 -> 1\n\
         \x20 Setting Program to 0: saved state changed: yes; present preset now: none reported; text that came: \"Rhodes\"\n\
         \n\
         3. MIDI program change, each sent from the state you left\n\
         \x20 Program change 0: saved state changed: no; present preset now: none reported; text that came: none\n\
         \x20 Program change 1: refused: this plugin takes no program change\n"
    );
}

#[test]
fn the_report_says_when_only_the_first_selectors_are_tried() {
    let selectors: Vec<Parameter> = (0..6).map(|id| parameter(id, "Program", 0.0, &[])).collect();
    let findings = Findings {
        found: found(),
        before: Look { state: Vec::new(), parameters: selectors.clone(), present: None },
        after: Look { state: Vec::new(), parameters: selectors, present: None },
        typed: String::new(),
        attempts: Vec::new(),
    };
    assert!(report(&findings).contains("  Look like a sound selector: 6 (the first 4 are tried)\n"));
}

#[test]
fn the_report_cuts_a_long_list_and_says_how_many_more_there_are() {
    let many: Vec<String> = (0..20).map(|at| format!("piece {at:02}")).collect();
    let findings = Findings {
        found: found(),
        before: Look { state: Vec::new(), parameters: Vec::new(), present: None },
        after: Look { state: many.join("\u{1}").into_bytes(), parameters: Vec::new(), present: None },
        typed: String::new(),
        attempts: Vec::new(),
    };
    let text = report(&findings);
    assert!(text.contains("  Text that came: \"piece 00\", \"piece 01\", \"piece 02\", \"piece 03\", \"piece 04\", \"piece 05\", \"piece 06\", \"piece 07\", \"piece 08\", \"piece 09\", \"piece 10\", \"piece 11\" and 8 more\n"), "{text}");
    assert!(text.contains("  Text that went: none\n"), "{text}");
    assert!(!text.contains("name you typed"), "{text}");
    assert!(text.contains("2. The plugin's parameters: none in global scope\n"), "{text}");
}

#[test]
fn a_property_list_nested_deeper_than_one_data_blob_is_scanned_not_walked() {
    let innermost = binary_property_list(&[[b"\x54".as_slice(), b"Clav"].concat()]);
    let inner = binary_property_list(&[[vec![0x4f, 0x10, u8::try_from(innermost.len()).expect("small")], innermost].concat()]);
    let outer = binary_property_list(&[[vec![0x4f, 0x10, u8::try_from(inner.len()).expect("small")], inner].concat()]);
    assert_eq!(readable_text(&outer), texts(&["bplist00TClav"]));
}
