use saw_plugin_host::{NoteAt, NoteEvent, Reply, Request, note_from_words, note_words, reply_from_line, reply_line, request_from_line, request_line};

#[test]
fn a_note_packed_into_words_unpacks_to_itself() {
    let notes = [
        NoteAt { frame: 0, event: NoteEvent::On { pitch: 69, velocity: 127 } },
        NoteAt { frame: 511, event: NoteEvent::Off { pitch: 0 } },
        NoteAt { frame: u32::MAX, event: NoteEvent::On { pitch: 127, velocity: 0 } },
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
