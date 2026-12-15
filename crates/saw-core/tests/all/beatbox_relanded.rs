use saw_core::{BeatboxedPass, Command, Note, HitSound, LandedBeatbox, Pad, PlacedHit, Project, Session, Sound, TaughtSounds, TimeSignature, TrackId, beatboxed_pass};

const FRAMES_A_SECOND: u32 = 48_000;
const FRAMES_A_BEAT: u64 = 24_000;
const BEAT: u64 = 960;
const EVEN: f32 = 0.3;
const BOOM: HitSound = HitSound { brightness: 62.0, low_share: 0.98, high_share: 0.0, noisiness: 0.02, decay: 0.2 };
const PSH: HitSound = HitSound { brightness: 3_200.0, low_share: 0.08, high_share: 0.2, noisiness: 0.3, decay: 0.12 };
const SLAP: HitSound = HitSound { brightness: 427.0, low_share: 0.44, high_share: 0.0, noisiness: 0.0, decay: 0.06 };

struct Kit {
    session: Session,
    drums: TrackId,
    keys: TrackId,
}

fn a_kit_and_keys() -> Kit {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let keys = project.add_track("Keys");
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    Kit { session: Session::new(project), drums, keys }
}

fn on_the_beats_from(first_beat: u64, sounds: &[HitSound]) -> Vec<PlacedHit> {
    (first_beat..).zip(sounds).map(|(beat, &sound)| PlacedHit { start_frame: beat * FRAMES_A_BEAT, loudness: EVEN, sound }).collect()
}

fn boom_and_psh_taught() -> TaughtSounds {
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, vec![BOOM]).expect("taught");
    taught.taught(Pad::Snare, vec![PSH]).expect("taught").0
}

fn landed(kit: &mut Kit, first_beat: u64, sounds: &[HitSound]) -> LandedBeatbox {
    let pass: BeatboxedPass = beatboxed_pass(&on_the_beats_from(first_beat, sounds), FRAMES_A_SECOND, kit.session.project(), &boom_and_psh_taught());
    kit.session.record_beatbox_pass(kit.drums, &pass, None).expect("the pass lands").1
}

fn pitches_from(session: &Session, track: TrackId, beat: u64) -> Vec<u8> {
    let mut notes: Vec<_> = session.project().timeline_notes().into_iter().filter(|note| note.track == track && note.start_tick >= beat * BEAT).collect();
    notes.sort_by_key(|note| note.start_tick);
    notes.iter().map(|note| note.pitch).collect()
}

fn slap_taught_as(pad: Pad) -> TaughtSounds {
    boom_and_psh_taught().taught(pad, vec![SLAP]).expect("taught").0
}

#[test]
fn a_take_relanded_after_teaching_puts_the_taught_hit_on_its_pad_as_one_undo_step_and_undo_restores_it() {
    let mut kit = a_kit_and_keys();
    let take = landed(&mut kit, 0, &[BOOM, SLAP, PSH]);
    let as_landed = pitches_from(&kit.session, kit.drums, 0);
    assert_ne!(as_landed[1], Pad::LowTom.pitch());
    assert_eq!(take.unclear(&boom_and_psh_taught()), 1);
    let steps = kit.session.done_step_ids().len();

    let changed = kit.session.reland_beatbox(std::slice::from_ref(&take), &slap_taught_as(Pad::LowTom)).unwrap();

    assert!(changed);
    assert_eq!(pitches_from(&kit.session, kit.drums, 0), [as_landed[0], Pad::LowTom.pitch(), as_landed[2]]);
    assert_eq!(kit.session.done_step_ids().len(), steps + 1, "one undo step");
    assert_eq!(take.unclear(&slap_taught_as(Pad::LowTom)), 0);
    kit.session.undo().unwrap();
    assert_eq!(pitches_from(&kit.session, kit.drums, 0), as_landed);
}

#[test]
fn nothing_taught_that_changes_a_hit_changes_nothing_and_makes_no_step() {
    let mut kit = a_kit_and_keys();
    let take = landed(&mut kit, 0, &[BOOM, PSH]);
    let steps = kit.session.done_step_ids().len();

    assert!(!kit.session.reland_beatbox(&[take], &boom_and_psh_taught()).unwrap());
    assert_eq!(kit.session.done_step_ids().len(), steps);
}

#[test]
fn only_the_take_relanded_changes_not_an_older_take_on_its_track_nor_another_track() {
    let mut kit = a_kit_and_keys();
    landed(&mut kit, 0, &[SLAP, BOOM]);
    kit.session.record_pass(kit.keys, &[Note::new(60, 0, BEAT, 90), Note::new(64, BEAT, BEAT, 90)], None).unwrap();
    let keys_before = pitches_from(&kit.session, kit.keys, 0);
    let later = landed(&mut kit, 4, &[SLAP, BOOM]);
    let older_before = pitches_from(&kit.session, kit.drums, 0)[..2].to_vec();

    kit.session.reland_beatbox(&[later], &slap_taught_as(Pad::LowTom)).unwrap();

    assert_eq!(pitches_from(&kit.session, kit.drums, 0)[..2], older_before[..], "the older take is as it was");
    assert_eq!(pitches_from(&kit.session, kit.drums, 4)[0], Pad::LowTom.pitch());
    assert_eq!(keys_before, [60, 64]);
    assert_eq!(pitches_from(&kit.session, kit.keys, 0), keys_before);
}

#[test]
fn a_note_changed_or_deleted_since_the_take_is_left_as_it_is() {
    let mut kit = a_kit_and_keys();
    let take = landed(&mut kit, 0, &[SLAP, SLAP]);
    let mut notes: Vec<_> = kit.session.project().timeline_notes().into_iter().filter(|note| note.track == kit.drums).collect();
    notes.sort_by_key(|note| note.start_tick);
    kit.session.edit(vec![Command::MoveNotes { notes: vec![notes[0].id], delta_ticks: 10, delta_pitch: 0 }]).unwrap();
    kit.session.edit(vec![Command::DeleteNotes { notes: vec![notes[1].id] }]).unwrap();
    let before = pitches_from(&kit.session, kit.drums, 0);

    assert!(!kit.session.reland_beatbox(&[take], &slap_taught_as(Pad::LowTom)).unwrap());
    assert_eq!(pitches_from(&kit.session, kit.drums, 0), before);
}

#[test]
fn a_hit_is_heard_as_the_nearest_taught_sound_however_far_and_as_none_before_any_teaching() {
    let (taught, boom) = TaughtSounds::default().taught(Pad::Kick, vec![BOOM]).expect("taught");
    assert_eq!(taught.nearest(&PSH), Some(boom));
    assert_eq!(TaughtSounds::default().nearest(&PSH), None);
}
