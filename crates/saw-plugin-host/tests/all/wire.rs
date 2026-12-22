use saw_plugin_host::{Edited, Parameter, NoteAt, NoteEvent, Pressed, Reply, Request, edited_from_line, edited_line, is_relisted_line, is_contents_not_held_line, relisted_line, contents_not_held_line, note_from_words, note_words, pressed_from_line, pressed_line, reply_from_line, reply_line, request_from_line, request_line};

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
    Parameter { id: 3, name: "Lowpass Cutoff, Frequency".to_string(), value: 1_200.5, least: 10.0, most: 24_000.0, unit: "Hz".to_string(), writable: true, value_names: Vec::new() }
}

fn shape() -> Parameter {
    let value_names = vec!["Sine".to_string(), "Saw. Bright".to_string(), String::new(), "Square=1".to_string()];
    Parameter { id: 9, name: "Shape".to_string(), value: 1.0, least: 0.0, most: 3.0, unit: String::new(), writable: false, value_names }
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
fn an_edit_written_as_a_line_reads_back_the_same_and_is_no_reply() {
    for state in [vec![0x00, 0x3f, 0xff], Vec::new()] {
        let edited = Edited { state, latency_frames: 96, tail_frames: 4800 };
        let line = edited_line(&edited);
        assert_eq!(edited_from_line(&line), Some(edited));
        assert!(reply_from_line(&line).is_err(), "{line:?}");
    }
}

#[test]
fn a_reply_is_no_edit() {
    assert_eq!(edited_from_line(&reply_line(&Reply::State { state: vec![1] })), None);
    assert_eq!(edited_from_line("edited 0 0 zz"), None);
    assert_eq!(edited_from_line("edited ab"), None);
}

#[test]
fn a_window_title_over_two_lines_is_sent_as_one() {
    let line = request_line(&Request::OpenWindow { title: "Lead\nsynth".to_string() });
    assert_eq!(request_from_line(&line), Ok(Request::OpenWindow { title: "Lead synth".to_string() }));
}

#[test]
fn a_press_written_as_a_line_reads_back_the_same_and_is_no_reply_or_edit() {
    let space = Pressed { key: " ".to_string(), code: "Space".to_string(), meta: false, shift: false, alt: false, ctrl: false, repeat: true, typing: false };
    let save_as = Pressed { key: "s".to_string(), code: "Unidentified".to_string(), meta: true, shift: true, alt: true, ctrl: true, repeat: false, typing: true };
    for pressed in [space, save_as] {
        let line = pressed_line(&pressed);
        assert_eq!(pressed_from_line(&line), Some(pressed));
        assert!(reply_from_line(&line).is_err(), "{line:?}");
        assert_eq!(edited_from_line(&line), None);
    }
}

#[test]
fn a_reply_or_a_broken_line_is_no_press() {
    assert_eq!(pressed_from_line(&reply_line(&Reply::Settled)), None);
    assert_eq!(pressed_from_line("pressed 10000 Space  "), None);
    assert_eq!(pressed_from_line("pressed 1000002 Space s"), None);
    assert_eq!(pressed_from_line("pressed 100000 Space"), None);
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

#[test]
fn a_change_of_controls_is_one_line_that_is_no_reply_edit_or_press() {
    let line = relisted_line();
    assert!(is_relisted_line(&line));
    assert!(reply_from_line(&line).is_err());
    assert_eq!(edited_from_line(&line), None);
    assert_eq!(pressed_from_line(&line), None);
    assert!(!is_relisted_line(&reply_line(&Reply::Settled)));
}

#[test]
fn contents_not_held_is_one_line_that_is_no_reply_edit_press_or_change_of_controls() {
    let line = contents_not_held_line();
    assert!(is_contents_not_held_line(&line));
    assert!(!is_relisted_line(&line));
    assert!(reply_from_line(&line).is_err());
    assert_eq!(edited_from_line(&line), None);
    assert_eq!(pressed_from_line(&line), None);
    assert!(!is_contents_not_held_line(&relisted_line()));
}
