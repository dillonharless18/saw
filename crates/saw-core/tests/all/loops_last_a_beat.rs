use crate::common;

use common::{BAR, C4, QUARTER, SIXTEENTH, four_four_bars_long, quarter_note, refused_changing_nothing};
use saw_core::{Clip, ClipChange, ClipId, Command, Note, Project, Session};

const SHORTER_THAN_A_BEAT: u64 = QUARTER - 1;
const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;

struct Keys {
    session: Session,
    blip: ClipId,
    riff: ClipId,
}

fn a_blip_shorter_than_a_beat_then_a_riff_on_bar_3() -> Keys {
    let mut project = four_four_bars_long(8);
    let keys = project.add_track("Keys");
    let blip = project.add_clip(Clip::midi(SHORTER_THAN_A_BEAT, vec![Note::new(C4, 0, SIXTEENTH, 100)]).named("Blip"));
    let riff = project.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0)]).named("Riff"));
    project.place_clip(keys, blip, 0);
    project.place_clip(keys, riff, BAR_3);
    Keys { session: Session::new(project), blip, riff }
}

fn opens_again(session: &Session) -> bool {
    Project::from_file_text(&session.project().to_file_text()).is_ok()
}

#[test]
fn looping_a_clip_shorter_than_a_beat_by_hand_is_refused_and_the_project_still_saves() {
    let mut keys = a_blip_shorter_than_a_beat_then_a_riff_on_bar_3();

    let refused = refused_changing_nothing(&mut keys.session, vec![Command::LoopClip { clip: keys.blip, end_tick: BAR_3 }]);

    assert_eq!(refused, "\"Blip\" is shorter than a beat, and a clip loops only if it lasts a beat at least: lengthen it first");
    assert!(opens_again(&keys.session));
}

#[test]
fn claude_looping_a_clip_shorter_than_a_beat_is_refused_and_the_project_still_saves() {
    let mut keys = a_blip_shorter_than_a_beat_then_a_riff_on_bar_3();
    let before = keys.session.project().to_file_text();

    let refused = keys.session.change_clip(ClipChange::Loop { track: "Keys", bar: 1, end_bar: 2 });

    assert!(refused.as_ref().is_err_and(|refusal| refusal.to_string().contains("shorter than a beat")), "{refused:?}");
    assert_eq!(keys.session.project().to_file_text(), before);
    assert!(opens_again(&keys.session));
}

#[test]
fn resizing_a_looped_clip_to_less_than_a_beat_is_refused_and_to_a_beat_is_not() {
    let mut keys = a_blip_shorter_than_a_beat_then_a_riff_on_bar_3();
    keys.session.edit(vec![Command::LoopClip { clip: keys.riff, end_tick: BAR_5 }]).unwrap();

    let refused = refused_changing_nothing(&mut keys.session, vec![Command::ResizeClip { clip: keys.riff, start_tick: BAR_3, end_tick: BAR_3 + SHORTER_THAN_A_BEAT }]);
    let to_a_beat = keys.session.edit(vec![Command::ResizeClip { clip: keys.riff, start_tick: BAR_3, end_tick: BAR_3 + QUARTER }]);

    assert!(refused.contains("\"Riff\" is shorter than a beat"), "{refused}");
    assert!(to_a_beat.is_ok(), "{to_a_beat:?}");
    assert!(opens_again(&keys.session));
}
