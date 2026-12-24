#![expect(dead_code, reason = "each test file uses only some of the shared helpers")]

pub mod audio_takes;
pub mod counting;
pub mod timing;
pub mod verse_and_chorus;

use saw_core::{Clip, ClipId, ClipOnTimeline, Command, Lyric, Note, NoteId, NoteRef, NotesWrite, Part, Project, Proposal, Session, TimeSignature, TrackId, WhySetAside};
use serde_json::Value;

pub const C4: u8 = 60;
pub const E4: u8 = 64;
pub const G4: u8 = 67;
pub const C5: u8 = 72;
pub const BAR: u64 = 3_840;
pub const SIXTEENTH: u64 = 240;
pub const EIGHTH: u64 = 480;
pub const QUARTER: u64 = 960;

pub const FIXTURE_CLIP_START: u64 = 2 * BAR;
pub const FIXTURE_CLIP_LENGTH: u64 = 2 * BAR;
pub const FIXTURE_CLIP_END: u64 = FIXTURE_CLIP_START + FIXTURE_CLIP_LENGTH;

pub fn four_four() -> Project {
    Project::new(120.0, TimeSignature::new(4, 4))
}

pub fn four_four_bars_long(bars: u32) -> Project {
    let mut project = four_four();
    project.apply(Command::SetLength { bars }).expect("an empty project can be lengthened");
    project
}

pub fn quarter_note(pitch: u8, start_tick: u64) -> Note {
    Note::new(pitch, start_tick, QUARTER, 100)
}

pub struct OneClip {
    pub project: Project,
    pub track: TrackId,
    pub clip: ClipId,
}

pub fn one_clip_project(clip: Clip, at_tick: u64) -> OneClip {
    let mut project = four_four();
    let clip = project.add_clip(clip);
    let track = project.add_track("Synth");
    project.place_clip(track, clip, at_tick);
    OneClip { project, track, clip }
}

pub fn project_with(notes: Vec<Note>) -> (Project, TrackId) {
    let OneClip { project, track, .. } = one_clip_project(Clip::midi(FIXTURE_CLIP_LENGTH, notes), FIXTURE_CLIP_START);
    (project, track)
}

pub const INTRO_FILL_AND_CHORUS_BARS: u32 = 16;
pub const FOUR_BARS: u64 = 4 * BAR;
pub const EIGHT_BARS: u64 = 8 * BAR;
pub const BAR_6: u64 = 5 * BAR;
pub const BAR_9: u64 = 8 * BAR;

pub struct IntroFillAndChorus {
    pub session: Session,
    pub track: TrackId,
    pub intro: ClipId,
    pub fill: ClipId,
    pub chorus: ClipId,
}

pub fn intro_fill_and_chorus_holding(intro: Vec<Note>, fill: Vec<Note>, chorus: Vec<Note>) -> IntroFillAndChorus {
    let mut project = four_four_bars_long(INTRO_FILL_AND_CHORUS_BARS);
    let track = project.add_track("Keys");
    let intro = project.add_clip(Clip::midi(FOUR_BARS, intro).named("Intro"));
    let fill = project.add_clip(Clip::midi(BAR, fill).named("Fill"));
    let chorus = project.add_clip(Clip::midi(EIGHT_BARS, chorus).named("Chorus"));
    project.place_clip(track, intro, 0);
    project.place_clip(track, fill, BAR_6);
    project.place_clip(track, chorus, BAR_9);
    IntroFillAndChorus { session: Session::new(project), track, intro, fill, chorus }
}

pub const GAP_FIXTURE_BARS: u32 = 8;
pub const GAP_FIXTURE_SECOND_CLIP_START: u64 = 6 * BAR;
pub const GAP_FIXTURE_CLIP_NAMES: [&str; 2] = ["Verse", "Chorus"];

pub fn two_clips_with_a_gap(first: Vec<Note>, second: Vec<Note>) -> (Project, TrackId) {
    let mut project = four_four_bars_long(GAP_FIXTURE_BARS);
    let track = project.add_track("Synth");
    let clips = [(first, FIXTURE_CLIP_START), (second, GAP_FIXTURE_SECOND_CLIP_START)];
    for ((notes, at_tick), name) in clips.into_iter().zip(GAP_FIXTURE_CLIP_NAMES) {
        let clip = project.add_clip(Clip::midi(FIXTURE_CLIP_LENGTH, notes).named(name));
        project.place_clip(track, clip, at_tick);
    }
    (project, track)
}

pub fn add_sixteenth(track: TrackId, pitch: u8, start_tick: u64) -> Command {
    Command::AddNote { track, pitch, start_tick, duration_ticks: SIXTEENTH, velocity: 100, lyric: Lyric::NONE }
}

pub type PitchStartDurationVelocity = (u8, u64, u64, u8);

pub type Kinds = Vec<(&'static str, usize)>;

pub fn kinds(part: &Part) -> Kinds {
    part.changed.kinds.iter().map(|count| (count.kind.name, count.notes)).collect()
}

pub fn labelled<'a>(track: &'a str, notes: &'a str, label: &'a str, into: Option<u32>) -> NotesWrite<'a> {
    NotesWrite { variation: Some(label), into, ..NotesWrite::new(track, 3, 3, notes) }
}

pub fn open_proposal_on(s: &mut Session, track: &str, bar: u32) -> Proposal {
    let one_note = format!("{bar}.1.000 C3 1/4 v100");
    s.write_notes(NotesWrite::new(track, bar, bar, &one_note)).unwrap().clone()
}

pub fn newest_set_aside(s: &Session) -> (&Proposal, WhySetAside) {
    let newest = &s.set_aside()[0];
    (&newest.proposal, newest.why)
}

pub fn ids_set_aside(s: &Session) -> Vec<u32> {
    s.set_aside().iter().map(|kept| kept.proposal.id).collect()
}

pub fn ref_of_note_at(s: &Session, track: TrackId, start_tick: u64) -> NoteRef {
    s.project().timeline_notes().iter().find(|n| n.track == track && n.start_tick == start_tick).expect("a note starts there").id
}

pub fn add_a_quarter_by_hand(s: &mut Session, track: TrackId, pitch: u8, start_tick: u64) {
    let end_tick = start_tick + QUARTER;
    let fill_where_no_clip_is = Command::FillGaps { track, start_tick, end_tick };
    let add = Command::AddNote { track, pitch, start_tick, duration_ticks: QUARTER, velocity: 100, lyric: Lyric::NONE };
    s.edit(vec![fill_where_no_clip_is, add]).expect("a note can be added by hand inside the project");
}

pub fn summary(p: &Project) -> Vec<PitchStartDurationVelocity> {
    p.timeline_notes()
        .iter()
        .map(|n| (n.pitch, n.start_tick, n.duration_ticks, n.velocity))
        .collect()
}

pub fn refs(p: &Project) -> Vec<NoteRef> {
    p.timeline_notes().iter().map(|n| n.id).collect()
}

pub fn refs_of<const N: usize>(p: &Project) -> [NoteRef; N] {
    refs(p).try_into().unwrap_or_else(|found: Vec<NoteRef>| panic!("expected {N} notes, found {}", found.len()))
}

pub fn saved_json(p: &Project) -> Value {
    serde_json::from_str(&p.to_file_text()).expect("a project file is JSON")
}

pub fn track_in(file: &mut Value, track: TrackId) -> &mut Value {
    let tracks = file["tracks"].as_array_mut().expect("a project file lists its tracks");
    tracks.iter_mut().find(|t| t["id"] == track.0).expect("the track is saved")
}

pub fn new_session() -> Session {
    Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4)))
}

pub fn refused_changing_nothing(s: &mut Session, commands: Vec<Command>) -> String {
    let before = s.project().to_file_text();
    let refusal = s.edit(commands).expect_err("the edit is refused").to_string();
    assert_eq!(s.project().to_file_text(), before, "nothing changed");
    refusal
}

pub fn saved_track(p: &Project, track: TrackId) -> Value {
    track_in(&mut saved_json(p), track).clone()
}

pub fn track_names(p: &Project) -> Vec<&str> {
    p.tracks().iter().map(|track| track.name.as_str()).collect()
}

pub fn clip_names(p: &Project) -> Vec<Vec<String>> {
    p.tracks().iter().map(|track| p.clips_on(track).iter().map(|on| on.clip.name().to_string()).collect()).collect()
}

pub fn clips_on_track(p: &Project, track: TrackId) -> Vec<ClipOnTimeline<'_>> {
    let track = p.tracks().iter().find(|t| t.id == track).expect("the track is there");
    p.clips_on(track)
}

pub fn placed(p: &Project, track: TrackId) -> Vec<(ClipId, u64, u64)> {
    clips_on_track(p, track).iter().map(|on| (on.placement.clip, on.placement.start_tick, on.clip.length_ticks)).collect()
}

pub fn clip_ids_in_list_order(p: &Project) -> Vec<ClipId> {
    saved_json(p)["clips"]
        .as_array()
        .expect("a project file lists its clips")
        .iter()
        .map(|clip| ClipId(clip["id"].as_u64().and_then(|id| u32::try_from(id).ok()).expect("a clip id is a u32")))
        .collect()
}

pub fn a_note_not_in_the_clip_of(real: NoteRef) -> NoteRef {
    NoteRef { note: NoteId(99), ..real }
}

pub fn heard_from(p: &Project, clip: ClipId) -> Vec<(NoteRef, u64)> {
    p.timeline_notes().iter().filter(|n| n.id.clip == clip).map(|n| (n.id, n.start_tick)).collect()
}

pub fn ticks_heard_from(p: &Project, clip: ClipId) -> Vec<u64> {
    heard_from(p, clip).iter().map(|(_, tick)| *tick).collect()
}

pub fn lengthened(p: &Project, clip: ClipId, length_ticks: u64) -> Command {
    Command::RestoreExtent { bars: p.length_bars(), loop_range: p.loop_range(), clip_lengths: vec![(clip, length_ticks)] }
}

pub fn set_clip_length(p: &mut Project, clip: ClipId, ticks: u64) {
    p.apply(lengthened(p, clip, ticks)).expect("a clip can be given any length");
}

pub fn reopened_with_glide_ms(p: &Project, track: TrackId, ms: Value) -> Result<Project, String> {
    let mut file = saved_json(p);
    track_in(&mut file, track)["glide_ms"] = ms;
    Project::from_file_text(&file.to_string()).map_err(|refused| refused.to_string())
}

pub fn glide_ms_of(p: &Project, track: TrackId) -> u32 {
    p.tracks().iter().find(|t| t.id == track).unwrap().glide_time.ms()
}

pub fn gliding_for(p: &Project, track: TrackId, ms: u32) -> Project {
    let reopened = reopened_with_glide_ms(p, track, serde_json::json!(ms)).unwrap();
    assert_eq!(glide_ms_of(&reopened, track), ms);
    reopened
}

fn all_but_the_id_counter(p: &Project) -> Value {
    let mut file = saved_json(p);
    file.as_object_mut().expect("a project file is an object").remove("next_id");
    file
}

#[track_caller]
pub fn assert_as_before_but_the_id_counter(p: &Project, before: &Project) {
    assert_eq!(all_but_the_id_counter(p), all_but_the_id_counter(before));
}

pub const ONE_BEAT_OF_32_16: u64 = 240;
pub const BAR_OF_32_16: u64 = 32 * ONE_BEAT_OF_32_16;
pub const TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16: u64 = saw_core::MAX_BARS as u64 * 32;
pub const LOWEST_LOOPED_PITCH: u8 = 36;

pub fn one_beat_clip_of_32_16_looping_to_the_end_of(bars: u32, notes: usize) -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(32, 16));
    project.apply(Command::SetLength { bars }).expect("a 32/16 project can be this long");
    let track = project.add_track("Keys");
    let chord = (0..notes).map(|i| Note::new(LOWEST_LOOPED_PITCH + i as u8, 0, ONE_BEAT_OF_32_16 / 2, 100)).collect();
    let clip = project.add_clip(Clip::midi(ONE_BEAT_OF_32_16, chord).named("Riff"));
    project.place(track, saw_core::ClipPlacement::at(clip, 0).looping_over(u64::from(saw_core::MAX_BARS) * BAR_OF_32_16));
    (project, track)
}

pub fn chat_opened_from(text: &str) -> Result<saw_core::storage::SavedChat, saw_core::storage::StorageError> {
    saw_core::storage::chat_from_saved_bytes(text.as_bytes().to_vec(), std::time::SystemTime::UNIX_EPOCH, &std::collections::HashSet::new())
}

pub fn chat_text(entries: &[saw_core::storage::ChatEntry], set_aside: &[saw_core::SetAside]) -> Result<String, saw_core::storage::StorageError> {
    saw_core::storage::chat_text_to_save(entries, &[], None, set_aside)
}
