use std::collections::BTreeSet;

use saw_plugin_host::{Edited, Parameter, NoteAt, NoteEvent, Unasked, Pressed, Reply, Request, note_from_words, note_words, unasked_from_line, unasked_line, reply_from_line, reply_line, request_from_line, request_line};

#[test]
fn a_note_packed_into_words_unpacks_to_itself() {
    let notes = [
        NoteAt { frame: 0, event: NoteEvent::On { pitch: 69, velocity: 127 } },
        NoteAt { frame: 511, event: NoteEvent::Off { pitch: 0 } },
        NoteAt { frame: u32::MAX, event: NoteEvent::On { pitch: 127, velocity: 0 } },
        NoteAt { frame: 300, event: NoteEvent::Control { controller: 1, value: 127 } },
        NoteAt { frame: 0, event: NoteEvent::Control { controller: 64, value: 0 } },
    ];
    for note in notes {
        let (frame, word) = note_words(note);
        assert_eq!(note_from_words(frame, word), Some(note));
    }
}

#[test]
fn a_word_of_no_known_kind_is_no_note() {
    assert_eq!(note_from_words(0, 7 << 16), None);
}

fn cutoff() -> Parameter {
    Parameter { id: 3, name: "Lowpass Cutoff, Frequency".to_string(), value: 1_200.5, least: 10.0, most: 24_000.0, unit: "Hz".to_string(), writable: true, logarithmic: true, can_ramp: false, value_names: Vec::new() }
}

fn shape() -> Parameter {
    let value_names = vec!["Sine".to_string(), "Saw. Bright".to_string(), String::new(), "Square=1".to_string()];
    Parameter { id: 9, name: "Shape".to_string(), value: 1.0, least: 0.0, most: 3.0, unit: String::new(), writable: false, logarithmic: false, can_ramp: true, value_names }
}

#[test]
fn every_request_written_as_a_line_reads_back_the_same() {
    let requests = [
        Request::Load { id: "fake:tone".to_string() },
        Request::Load { id: "au:aumu:dls :appl".to_string() },
        Request::GetState,
        Request::SetState { state: vec![0, 1, 0xab, 0xff] },
        Request::SetState { state: Vec::new() },
        Request::Reset,
        Request::Report,
        Request::OpenWindow { title: "Lead synth".to_string() },
        Request::OpenWindow { title: String::new() },
        Request::CloseWindow,
        Request::Settle,
        Request::Controls,
        Request::SetControls { settings: vec![(0, 0.5), (7, -96.0), (u32::MAX, 24_000.0)] },
        Request::SetControls { settings: Vec::new() },
    ];
    for request in requests {
        let line = request_line(&request);
        assert!(!line.contains('\n'), "{line:?}");
        assert_eq!(request_from_line(&line), Ok(request));
    }
}

#[test]
fn every_reply_written_as_a_line_reads_back_the_same() {
    let replies = [
        Reply::Loaded,
        Reply::State { state: vec![0x10, 0x00, 0x7f] },
        Reply::State { state: Vec::new() },
        Reply::StateSet,
        Reply::Reset,
        Reply::Report { latency_frames: 64, tail_frames: 48_000 },
        Reply::Refused { reason: "no plugin is loaded".to_string() },
        Reply::WindowOpened,
        Reply::WindowClosed,
        Reply::Settled,
        Reply::Controls { controls: vec![cutoff(), shape()] },
        Reply::Controls { controls: Vec::new() },
        Reply::Controls { controls: vec![Parameter { value_names: vec![String::new()], ..shape() }] },
        Reply::ControlsSet { edited: Edited { state: vec![0xca, 0xfe], latency_frames: 64, tail_frames: 96_000 } },
        Reply::ControlsSet { edited: Edited { state: Vec::new(), latency_frames: 0, tail_frames: 0 } },
    ];
    for reply in replies {
        let line = reply_line(&reply);
        assert!(!line.contains('\n'), "{line:?}");
        assert_eq!(reply_from_line(&line), Ok(reply));
    }
}

#[test]
fn a_refusal_over_two_lines_is_sent_as_one() {
    let line = reply_line(&Reply::Refused { reason: "first\nsecond".to_string() });
    assert_eq!(reply_from_line(&line), Ok(Reply::Refused { reason: "first second".to_string() }));
}

#[test]
fn a_line_that_is_no_request_is_refused_in_words() {
    for (line, words) in [("dance", "\"dance\" is no request"), ("set-state 0g", "\"0g\" is not hex bytes"), ("set-state abc", "\"abc\" is not hex bytes"), ("load", "a load names no plugin")] {
        assert_eq!(request_from_line(line).map_err(|refused| refused.to_string()), Err(words.to_string()));
    }
}

#[test]
fn a_line_that_is_no_reply_is_refused_in_words() {
    for (line, words) in [("bow", "\"bow\" is no reply"), ("report 1", "\"1\" is not a latency and a tail"), ("report a b", "\"a b\" is not a latency and a tail"), ("state zz", "\"zz\" is not hex bytes")] {
        assert_eq!(reply_from_line(line).map_err(|refused| refused.to_string()), Err(words.to_string()));
    }
}

#[test]
fn a_reply_is_no_unasked_line() {
    assert_eq!(unasked_from_line(&reply_line(&Reply::State { state: vec![1] })), None);
    assert_eq!(unasked_from_line(&reply_line(&Reply::Settled)), None);
}

#[test]
fn an_edit_with_a_bad_field_is_no_unasked_line() {
    assert_eq!(unasked_from_line("edited 0 0 zz"), None);
    assert_eq!(unasked_from_line("edited ab"), None);
}

#[test]
fn a_window_title_over_two_lines_is_sent_as_one() {
    let line = request_line(&Request::OpenWindow { title: "Lead\nsynth".to_string() });
    assert_eq!(request_from_line(&line), Ok(Request::OpenWindow { title: "Lead synth".to_string() }));
}

const A_KNOB_NUMBERED_BY_FOUR_LETTERS: u32 = 1_818_453_875;

fn every_unasked() -> Vec<Unasked> {
    let space = Pressed { key: " ".to_string(), code: "Space".to_string(), meta: false, shift: false, alt: false, ctrl: false, repeat: true, typing: false };
    let save_as = Pressed { key: "s".to_string(), code: "Unidentified".to_string(), meta: true, shift: true, alt: true, ctrl: true, repeat: false, typing: true };
    vec![
        Unasked::Edited(Edited { state: vec![0x00, 0x3f, 0xff], latency_frames: 96, tail_frames: 4800 }),
        Unasked::Edited(Edited { state: Vec::new(), latency_frames: 96, tail_frames: 4800 }),
        Unasked::Pressed(space),
        Unasked::Pressed(save_as),
        Unasked::Grabbed { control: 0 },
        Unasked::Grabbed { control: A_KNOB_NUMBERED_BY_FOUR_LETTERS },
        Unasked::Relisted,
        Unasked::ContentsNotHeld,
    ]
}

fn kind_of(unasked: &Unasked) -> &'static str {
    match unasked {
        Unasked::Edited(_) => "edited",
        Unasked::Pressed(_) => "pressed",
        Unasked::Grabbed { .. } => "grabbed",
        Unasked::Relisted => "relisted",
        Unasked::ContentsNotHeld => "contents not held",
    }
}

#[test]
fn the_unasked_lines_tried_have_every_kind() {
    let kinds: BTreeSet<&str> = every_unasked().iter().map(kind_of).collect();
    assert_eq!(kinds, BTreeSet::from(["edited", "pressed", "grabbed", "relisted", "contents not held"]));
}

#[test]
fn every_unasked_line_reads_back_the_same_and_is_no_reply() {
    for unasked in every_unasked() {
        let line = unasked_line(&unasked);
        assert_eq!(unasked_from_line(&line), Some(unasked), "{line:?}");
        assert!(reply_from_line(&line).is_err(), "{line:?}");
    }
}

#[test]
fn a_grab_that_names_no_knob_by_number_is_no_unasked_line() {
    assert_eq!(unasked_from_line("grabbed"), None);
    assert_eq!(unasked_from_line("grabbed Cutoff"), None);
    assert_eq!(unasked_from_line("grabbed -1"), None);
}

#[test]
fn a_bare_word_with_more_after_it_is_no_unasked_line() {
    for unasked in [Unasked::Relisted, Unasked::ContentsNotHeld] {
        let line = format!("{} ", unasked_line(&unasked));
        assert_eq!(unasked_from_line(&line), None, "{line:?}");
    }
}

#[test]
fn a_broken_press_is_no_unasked_line() {
    assert_eq!(unasked_from_line("pressed 10000 Space  "), None);
    assert_eq!(unasked_from_line("pressed 1000002 Space s"), None);
    assert_eq!(unasked_from_line("pressed 100000 Space"), None);
}

#[test]
fn a_setting_with_no_value_or_no_id_is_no_request() {
    for line in ["set-controls 3", "set-controls =0.5", "set-controls 3=loud", "controls 1"] {
        assert!(request_from_line(line).is_err(), "{line:?}");
    }
}

#[test]
fn a_control_missing_a_field_is_no_reply() {
    assert!(reply_from_line("controls 3,1,0,1,1,,").is_err());
}
