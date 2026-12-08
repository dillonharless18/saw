use saw_core::{Clip, ClipId, Session, TrackId};

use super::{BAR, BAR_9, C4, E4, FOUR_BARS, G4, four_four_bars_long, quarter_note};

pub const BARS: u32 = 16;
pub const NOT_A_CLIP: ClipId = ClipId(99);

pub struct Keys {
    pub session: Session,
    pub track: TrackId,
    pub verse: ClipId,
    pub chorus: ClipId,
}

pub fn verse_then_chorus_at(chorus_start: u64) -> Keys {
    let mut project = four_four_bars_long(BARS);
    let track = project.add_track("Keys");
    let verse_notes = vec![quarter_note(C4, 0), quarter_note(E4, BAR), quarter_note(G4, 3 * BAR)];
    let verse = project.add_clip(Clip::midi(FOUR_BARS, verse_notes).named("Verse"));
    let chorus = project.add_clip(Clip::midi(FOUR_BARS, vec![quarter_note(C4, 0), quarter_note(G4, 3 * BAR)]).named("Chorus"));
    project.place_clip(track, verse, 0);
    project.place_clip(track, chorus, chorus_start);
    Keys { session: Session::new(project), track, verse, chorus }
}

pub fn verse_then_a_gap_then_chorus() -> Keys {
    verse_then_chorus_at(BAR_9)
}
