use crate::notation::{quoted, quoted_name};
use crate::singer::{self, Singer};
use crate::storage::UNTITLED;
use crate::{Project, ReverbSend, Track, TrackId, track_midi_file};

pub const MIDI_ENDING: &str = "mid";
const STEM_ENDING: &str = "wav";
const REVERB_STEM_NAME: &str = "Reverb";
const MIX_SUFFIX: &str = " Mix";
const NOT_IN_A_FILE_NAME: [char; 3] = ['/', '\\', ':'];
const IN_THEIR_PLACE: char = '-';

pub fn midi_file_name(project_name: &str) -> String {
    format!("{}.{MIDI_ENDING}", safe_for_a_file(project_name))
}

pub fn stem_file_name(number: usize, track_name: &str) -> String {
    format!("{number:02} {}.{STEM_ENDING}", safe_for_a_file(track_name))
}

pub fn mix_file_name(project_name: &str) -> String {
    format!("{}{MIX_SUFFIX}.{STEM_ENDING}", safe_for_a_file(project_name))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemToWrite {
    pub track: TrackId,
    pub file_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilentTracks {
    LeaveOut,
    Include,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReverbStemToWrite {
    pub sending: Vec<TrackId>,
    pub file_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    pub project: Project,
    pub stems: Vec<StemToWrite>,
    pub reverb: Option<ReverbStemToWrite>,
    pub mix: Option<Project>,
}

pub fn export_of(project: &Project, silent: SilentTracks) -> Export {
    let left_out = match silent {
        SilentTracks::LeaveOut => project.silent_tracks(),
        SilentTracks::Include => Vec::new(),
    };
    let exported = project.without_tracks(&left_out);
    Export { stems: stems_kept(project, &left_out), reverb: reverb_stem(&exported, project.tracks().len()), mix: mix_of(&exported, silent), project: exported }
}

fn mix_of(exported: &Project, silent: SilentTracks) -> Option<Project> {
    let heard = match silent {
        _ if exported.tracks().is_empty() => return None,
        SilentTracks::LeaveOut => exported.clone(),
        SilentTracks::Include => exported.with_no_track_muted_or_soloed(),
    };
    Some(heard)
}

fn stems_kept(project: &Project, left_out: &[TrackId]) -> Vec<StemToWrite> {
    let numbered = project.tracks().iter().zip(1..);
    numbered
        .filter(|(track, _)| !left_out.contains(&track.id))
        .map(|(track, number)| StemToWrite { track: track.id, file_name: stem_file_name(number, &track.name) })
        .collect()
}

fn reverb_stem(exported: &Project, tracks_listed: usize) -> Option<ReverbStemToWrite> {
    let tracks = exported.tracks();
    let a_send_is_up = tracks.iter().any(sends_at_some_point);
    a_send_is_up.then(|| ReverbStemToWrite {
        sending: tracks.iter().map(|track| track.id).collect(),
        file_name: stem_file_name(tracks_listed + 1, REVERB_STEM_NAME),
    })
}

fn sends_at_some_point(track: &Track) -> bool {
    let curve = &track.automation.reverb_send;
    if curve.is_empty() { track.strip.reverb_send != ReverbSend::NONE } else { curve.points().iter().any(|point| point.value > 0.0) }
}

fn safe_for_a_file(name: &str) -> String {
    let replaced: String = name.chars().map(|c| if NOT_IN_A_FILE_NAME.contains(&c) || c.is_control() { IN_THEIR_PLACE } else { c }).collect();
    let trimmed = replaced.trim().trim_start_matches('.').trim();
    if trimmed.is_empty() { UNTITLED.to_string() } else { trimmed.to_string() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackExport {
    pub track_name: String,
    pub file_name: String,
    pub bytes: Vec<u8>,
    pub singer: Option<&'static Singer>,
}

impl TrackExport {
    pub fn panel_title(&self) -> String {
        format!("{}: “{}” as one MIDI file, with its notes, words, tempo and time signature.", singer::export_words(self.singer), self.track_name)
    }

    pub fn exported_words(&self, written_as: &str) -> String {
        singer::exported_words(written_as, self.singer)
    }
}

pub fn track_export(project: &Project, track: TrackId, plugin_name: impl FnOnce(&str) -> String) -> Result<TrackExport, String> {
    let found = project.tracks().iter().find(|there| there.id == track).ok_or_else(|| "That track is no longer in the song.".to_string())?;
    let bytes = track_midi_file(project, track).ok_or_else(|| format!("“{}” is an audio track, which holds no notes to export.", found.name))?;
    let singer = found.instrument.as_ref().and_then(|plugin| singer::singer_playing(&plugin_name(&plugin.id)));
    Ok(TrackExport { track_name: found.name.clone(), file_name: midi_file_name(&found.name), bytes, singer })
}

pub fn track_named(project: &Project, name: &str) -> Result<TrackId, String> {
    project.track_called(name).map(|track| track.id).map_err(|known| format!("There is no track named {}. The tracks are: {}.", quoted_name(name), quoted(&known)))
}
