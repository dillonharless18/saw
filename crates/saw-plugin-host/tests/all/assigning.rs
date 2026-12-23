use saw_plugin_host::assigning::{Findings, NotWritten, Reloaded, Renamed, Unplaced, Written, another_preset, first_assigned, own_data, picked_another, report, slots_renamed, transplanted, with_own_data};
use saw_plugin_host::which_sound::Look;
use saw_plugin_host::{Found, Parameter, PluginKind, Preset};

fn slot(id: u32, name: &str) -> Parameter {
    Parameter { id, name: name.to_string(), value: 0.0, least: 0.0, most: 1.0, unit: String::new(), writable: true, logarithmic: false, can_ramp: false, value_names: Vec::new() }
}

fn renamed(id: u32, was: &str, now: &str) -> Renamed {
    Renamed { id, was: was.to_string(), now: now.to_string() }
}

fn data_object(data: &[u8]) -> Vec<u8> {
    if data.len() < 15 {
        return [vec![0x40 | u8::try_from(data.len()).expect("short")], data.to_vec()].concat();
    }
    [vec![0x4f, 0x10, u8::try_from(data.len()).expect("not long")], data.to_vec()].concat()
}

fn property_list(objects: &[Vec<u8>]) -> Vec<u8> {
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

fn state(own: &[u8]) -> Vec<u8> {
    property_list(&[[b"\x54".as_slice(), b"data"].concat(), data_object(b"small"), data_object(own), [b"\x54".as_slice(), b"name"].concat()])
}

#[test]
fn a_slot_that_comes_to_name_a_control_is_renamed_and_a_slot_that_appears_is_renamed_from_nothing() {
    let before = [slot(1, "Parameter 1"), slot(2, "Parameter 2")];
    let after = [slot(1, "Parameter 1"), slot(2, "Part 1/Filter/Cutoff"), slot(3, "Part 1/Volume")];
    assert_eq!(slots_renamed(&before, &after), vec![renamed(2, "Parameter 2", "Part 1/Filter/Cutoff"), renamed(3, "", "Part 1/Volume")]);
}

#[test]
fn the_plugins_own_data_is_the_largest_data_in_the_saved_property_list_or_the_whole_state_if_it_is_not_one() {
    assert_eq!(own_data(&state(b"the plugin's own bytes")), b"the plugin's own bytes");
    assert_eq!(own_data(b"<xml>not a property list</xml>"), b"<xml>not a property list</xml>");
}

#[test]
fn the_plugins_own_data_is_replaced_and_every_object_after_it_still_reads() {
    let longer = vec![7_u8; 200];
    let written = with_own_data(&state(b"the plugin's own bytes"), &longer).expect("written");
    assert_eq!(written, state(&longer));
    assert_eq!(own_data(&written), longer.as_slice());
}

#[test]
fn own_data_shorter_than_fifteen_bytes_keeps_its_length_in_its_marker() {
    let written = with_own_data(&state(b"the plugin's own bytes"), b"tiny").expect("written");
    assert_eq!(own_data(&written), b"small");
    assert!(written.windows(5).any(|window| window == b"\x44tiny"), "{written:?}");
}

#[test]
fn offsets_past_255_bytes_make_the_offset_table_wider() {
    let longer = vec![7_u8; 400];
    let written = with_own_data(&state(b"the plugin's own bytes"), &longer).expect("written");
    assert_eq!(written[written.len() - 26], 2);
    assert_eq!(own_data(&written), longer.as_slice());
    let name_at = written.len() - 32 - 4 * 2;
    let offset_of_name = usize::from(u16::from_be_bytes([written[name_at + 6], written[name_at + 7]]));
    assert_eq!(&written[offset_of_name..offset_of_name + 5], b"\x54name");
}

#[test]
fn a_state_that_is_not_a_property_list_is_replaced_whole() {
    assert_eq!(with_own_data(b"whole", b"other"), Some(b"other".to_vec()));
}

#[test]
fn an_assignment_is_written_into_another_state_where_the_same_bytes_surround_it() {
    let before = state(b"<slots><slot id=7/><slot id=8/></slots><sound>Lead</sound>");
    let after = state(b"<slots><slot id=7 target=cutoff/><slot id=8/></slots><sound>Lead</sound>");
    let base = state(b"<slots><slot id=7/><slot id=8/></slots><sound>Warm Pad</sound>");
    let written = transplanted(&base, &before, &after).expect("placed");
    assert_eq!(own_data(&written.state), b"<slots><slot id=7 target=cutoff/><slot id=8/></slots><sound>Warm Pad</sound>");
    assert_eq!((written.went, written.came), (0, 14));
}

#[test]
fn the_smallest_context_that_is_unique_is_used() {
    let before = state(b"ab1111Y3333 cd1111Y3333");
    let after = state(b"ab1111Y3333 cd1111Z3333");
    let base = state(b"xb1111Y3333 cd1111Y3333");
    let written = transplanted(&base, &before, &after).expect("placed");
    assert_eq!(own_data(&written.state), b"xb1111Y3333 cd1111Z3333");
    assert_eq!(written.context, 5);
}

#[test]
fn an_assignment_is_not_placed_where_the_surrounding_bytes_are_not_found() {
    let before = state(b"<slot id=7/><slot id=8/>");
    let after = state(b"<slot id=7 target=cutoff/><slot id=8/>");
    assert_eq!(transplanted(&state(b"something else entirely, longer than that"), &before, &after).map(|written| written.context), Err(Unplaced::NotFound));
}

#[test]
fn an_assignment_is_not_placed_where_the_surrounding_bytes_repeat() {
    let before = state(b"1111X2222");
    let after = state(b"1111Y2222");
    assert_eq!(transplanted(&state(b"1111X2222 1111X2222"), &before, &after).map(|written| written.context), Err(Unplaced::NotUnique));
}

#[test]
fn no_change_between_before_and_after_is_nothing_to_place() {
    let before = state(b"same");
    assert_eq!(transplanted(&before, &before, &before).map(|written| written.context), Err(Unplaced::NoChange));
}

fn found() -> Found {
    Found { id: "au:aumu:Syn2:IKMu".to_string(), name: "Syntronik 2".to_string(), maker: "IK Multimedia".to_string(), kind: PluginKind::Instrument, declared: vec![] }
}

fn look(own: &[u8], parameters: Vec<Parameter>) -> Look {
    Look { state: state(own), parameters, present: None }
}

fn findings() -> Findings {
    Findings {
        found: found(),
        typed: "Cutoff".to_string(),
        before: look(b"<slots><slot id=2/></slots>", vec![slot(1, "Parameter 1"), slot(2, "Parameter 2")]),
        after: look(b"<slots><slot id=2 target=\"Cutoff\"/></slots>", vec![slot(1, "Parameter 1"), slot(2, "Part 1/Cutoff")]),
        reloaded: Ok(Reloaded { as_loaded: vec![slot(1, "Parameter 1"), slot(2, "Parameter 2")], with_state: vec![slot(1, "Parameter 1"), slot(2, "Part 1/Cutoff")] }),
        written: Ok(Written { into: "factory preset 3  Warm Pad".to_string(), context: 6, went: 0, came: 17, renamed: vec![renamed(2, "Parameter 2", "Part 1/Cutoff")] }),
        swept: Some("yes".to_string()),
        other_sound: Some(look(b"<sound>Warm Pad</sound><slots><slot id=2/></slots>", vec![slot(1, "Parameter 1"), slot(2, "Parameter 2")])),
    }
}

#[test]
fn the_report_says_whether_the_assignment_is_kept_reloads_can_be_written_and_moves_the_window() {
    let text = report(&findings());
    for expected in [
        "Syntronik 2 by IK Multimedia (au:aumu:Syn2:IKMu), an instrument",
        "1. What assigning one control changed",
        "Saved state changed: yes",
        "Text that came: ",
        "\"Cutoff\"",
        "Controls renamed: 1",
        "2: \"Parameter 2\" -> \"Part 1/Cutoff\" (says what it does: yes)",
        "The name you typed, \"Cutoff\", is in the saved state: yes; names a control: yes",
        "3. After you picked another sound in the window",
        "Still assigned: 0 of 1",
        "4. A fresh copy loaded with the assigned state",
        "Already renamed as it loads, before it is given the state: 0",
        "Renamed once it is given the assigned state: 1",
        "5. SAW writes the assignment into another state",
        "Into: factory preset 3  Warm Pad",
        "Placed by 6 bytes of context each side: 0 bytes replaced by 17",
        "2. Setting the assigned control from SAW, announced",
        "The window followed: yes",
    ] {
        assert!(text.contains(expected), "{expected:?} not in:\n{text}");
    }
}

#[test]
fn the_report_says_plainly_when_nothing_was_renamed_or_the_assignment_could_not_be_placed() {
    let text = report(&Findings {
        reloaded: Err("it would not take the state".to_string()),
        written: Err(NotWritten::Unplaced(Unplaced::NotFound)),
        swept: None,
        other_sound: None,
        after: look(b"<slots><slot id=2/></slots>", vec![slot(1, "Parameter 1"), slot(2, "Parameter 2")]),
        ..findings()
    });
    for expected in [
        "Saved state changed: no",
        "Controls renamed: 0",
        "refused: it would not take the state",
        "not placed: the bytes around the change are not in that state",
        "not tried: no control was renamed",
        "not tried: no other sound was picked, or the saved state did not change",
    ] {
        assert!(text.contains(expected), "{expected:?} not in:\n{text}");
    }
}

#[test]
fn a_scratch_copy_that_will_not_load_is_reported_as_refused_not_as_unplaced() {
    let text = report(&Findings { written: Err(NotWritten::Refused("no such plugin".to_string())), ..findings() });
    assert!(text.contains("  refused: no such plugin"), "{text}");
}

#[test]
fn own_data_filled_in_from_nothing_is_not_found_rather_than_searched_for_as_empty() {
    assert_eq!(transplanted(b"", b"", b"assigned").map(|written| written.context), Err(Unplaced::NotFound));
}

#[test]
fn the_assignment_is_written_into_the_same_object_even_where_another_state_holds_a_larger_one() {
    let before = state(b"<slot id=7/><slot id=8/>");
    let after = state(b"<slot id=7 target=cutoff/><slot id=8/>");
    let sample = data_object(&[9_u8; 100]);
    let base = property_list(&[[b"\x54".as_slice(), b"data"].concat(), sample.clone(), data_object(b"<slot id=7/><slot id=8/>"), [b"\x54".as_slice(), b"name"].concat()]);
    let written = transplanted(&base, &before, &after).expect("placed");
    let wanted = property_list(&[[b"\x54".as_slice(), b"data"].concat(), sample, data_object(b"<slot id=7 target=cutoff/><slot id=8/>"), [b"\x54".as_slice(), b"name"].concat()]);
    assert_eq!(written.state, wanted);
}

#[test]
fn the_control_swept_is_the_first_one_assigned() {
    let after = [slot(1, "Parameter 1"), slot(2, "Part 1/Cutoff")];
    assert_eq!(first_assigned(&[slot(1, "Parameter 1"), slot(2, "Parameter 2")], &after).map(|control| control.name), Some("Part 1/Cutoff".to_string()));
    assert_eq!(first_assigned(&after, &after), None);
}

#[test]
fn another_preset_is_any_but_the_present_one() {
    let presets = [Preset { number: 0, name: "Untitled".to_string() }, Preset { number: 1, name: "Pad".to_string() }];
    assert_eq!(another_preset(&presets, Some(&presets[0])), Some(presets[1].clone()));
    assert_eq!(another_preset(&presets[..1], Some(&presets[0])), None);
}

#[test]
fn another_sound_counts_as_picked_only_if_the_state_moved_from_where_the_probe_left_it() {
    let left_as = look(b"<sound>Lead</sound>", Vec::new());
    assert_eq!(picked_another(&left_as, left_as.clone()), None);
    let other = look(b"<sound>Pad</sound>", Vec::new());
    assert_eq!(picked_another(&left_as, other.clone()), Some(other));
}
