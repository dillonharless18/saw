use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use saw_core::{
    Automated, AutomationPoint, BringBackError, Changed, Clip, ClipContent, ClipId, ClipOnTimeline, Command, CommandError, Curve, CurveEdit, Cycling, Grid, HandStep, Hearing, KINDS_OF_CHANGE, Key, KeptNow, KindOfChange, LiveSetting, CountInSwitch, Lyric, Metronome, MissingAudio, Note, NoteId, NoteRef, PADS, Pad, Part, PickedRow, Project, Proposal, REST_VOLUME, RecordInput, ReverbPart, SCALES, SOUNDS, Session, Sound, TrackKind,
    TimeSignature, TimelineNote, ToolbarItem, Track, TrackHeads, TrackId, TrackSetting, Variation, Which, WhySetAside,
};
use saw_engine::output::{OutputInfo, start_default_output};
use saw_engine::{AudioPool, DefaultMic, EngineHandle, Keyboards, KeysShowing, Sent, Sequence, audio_regions};
use security_framework::passwords::{get_generic_password, set_generic_password};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuEvent};
use tauri::{AppHandle, Manager};
use for_the_engine::ForTheEngine;
use where_saved::WhereSaved;

pub use editor_route::PageEditor;

#[cfg(target_os = "macos")]
mod apple_speech;
mod asking;
mod click;
mod theme;
mod track_heads;
mod track_menu;
mod mix_undo;
mod dictating;
mod dictation;
mod editor_route;
mod exporting;
mod files;
mod humming;
mod importing;
mod keyboard;
mod layouts;
mod kept_helper;
mod leaving;
mod menus;
mod meter_hold;
mod outside_apps;
pub mod effect_helpers;
pub mod for_the_engine;
pub mod helper_starts;
#[cfg(target_os = "macos")]
pub mod plugin_helper;
pub mod plugin_helpers;
pub mod plugin_scan;
mod plugin_tracks;
#[cfg(test)]
mod usage_descriptions;
mod quit;
mod recorder;
mod reporter;
mod settings;
mod settings_window;
mod sound_settings_page;
mod takes;
mod toolbar;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod the_clips_shown_switch;
#[cfg(test)]
mod the_grid_choice;
#[cfg(test)]
mod the_layouts;
#[cfg(test)]
mod the_toolbar_choice;
#[cfg(test)]
mod the_sound_menus_switch;
#[cfg(test)]
mod the_sound_settings_window;
#[cfg(test)]
mod the_count_in_switch;
#[cfg(test)]
mod the_helpers_ship;
#[cfg(test)]
mod the_plugin_starters_run_off_the_main_thread;
#[cfg(test)]
mod the_record_snap_switch;
#[cfg(test)]
mod the_metronome_switch;
mod tools;
mod waveforms;
mod where_saved;
mod while_recording;


struct AppState {
    engine: Arc<Mutex<EngineHandle>>,
    keys: KeysShowing,
    keyboards: Mutex<Keyboards>,
    session: Arc<Mutex<Session>>,
    where_saved: Arc<Mutex<WhereSaved>>,
    opened: Arc<AtomicU64>,
    outside_apps: Mutex<Option<saw_channel::Listening>>,
    launch_notice: Mutex<Option<String>>,
    voice: Mutex<humming::Voice>,
    takes: Mutex<takes::Takes>,
    recorder: Mutex<recorder::Gathering>,
    dictation: Mutex<dictation::Dictation>,
    editor: Arc<editor_route::EditorRoute>,
    audio: Mutex<AudioPool>,
    audio_picks: Mutex<importing::AudioPicks>,
    exporting: Arc<AtomicBool>,
    grid_step_sent: AtomicU64,
    plugins: Arc<Mutex<plugin_helpers::PluginHelpers>>,
    scan: Arc<Mutex<plugin_scan::PluginScan>>,
    find: plugin_scan::Find,
    sample_rate: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectView {
    tempo_bpm: f64,
    time_signature: TimeSignatureDto,
    ticks_per_beat: u64,
    ticks_per_bar: u64,
    length_bars: u32,
    length_ticks: u64,
    cycle_range: TickRange,
    cycle_on: bool,
    key: Option<KeyView>,
    tracks: Vec<TrackView>,
    others_shown: bool,
    clips_shown: bool,
    sound_menus: bool,
    grid_ticks: u64,
    toolbar_hidden: Vec<ToolbarItem>,
    track_heads: TrackHeads,
    record_input: RecordInput,
    key_snap: bool,
    metronome_on: bool,
    count_in_on: bool,
    record_snap: bool,
    master_volume: u8,
    master_volume_curve: Vec<CurvePointView>,
    reverb_size: u8,
    reverb_mix: u8,
    rest_volume: f32,
    sounds: Vec<SoundView>,
    pads: Vec<PadView>,
    kinds_of_change: Vec<KindOfChangeView>,
    track_id: Option<u32>,
    notes: Vec<NoteView>,
    repeats: Vec<RepeatView>,
    proposal: Option<ProposalView>,
    set_aside: Vec<SetAsideView>,
    done_steps: Vec<u64>,
    redo_step: Option<u64>,
    unsaved: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyView {
    root: u8,
    scale: &'static str,
    pitch_classes: Vec<u8>,
}

impl From<Key> for KeyView {
    fn from(key: Key) -> Self {
        KeyView {
            root: key.root(),
            scale: key.scale().id,
            pitch_classes: key.pitch_classes(),
        }
    }
}

#[derive(Serialize)]
struct ScaleView {
    id: &'static str,
    name: &'static str,
}

#[derive(Deserialize)]
struct KeyDto {
    root: u8,
    scale: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProposalView {
    id: u32,
    variations: Vec<VariationView>,
    picked_for_all: Option<usize>,
    tracks: Vec<PickRowView>,
    parts: Vec<PartView>,
    hearing: HearingDto,
    not_applied: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PartView {
    track_id: u32,
    range: TickRange,
    removed: Vec<NoteRefDto>,
    added: Vec<ProposedNote>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum HearingDto {
    Original,
    Proposal,
}

impl From<Hearing> for HearingDto {
    fn from(hearing: Hearing) -> Self {
        match hearing {
            Hearing::Original => HearingDto::Original,
            Hearing::Proposal => HearingDto::Proposal,
        }
    }
}

impl From<HearingDto> for Hearing {
    fn from(hearing: HearingDto) -> Self {
        match hearing {
            HearingDto::Original => Hearing::Original,
            HearingDto::Proposal => Hearing::Proposal,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetAsideView {
    id: u32,
    why: WhySetAsideDto,
    picked_for_all: Option<usize>,
    variations: Vec<VariationView>,
    tracks: Vec<PickRowView>,
    cant_bring_back: Option<String>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum WhySetAsideDto {
    Rejected,
    HandEdit,
    Undo,
    Redo,
    Replaced,
    TrackChange,
    ClipChange,
    CutOff,
    Saved,
}

impl From<WhySetAside> for WhySetAsideDto {
    fn from(why: WhySetAside) -> Self {
        match why {
            WhySetAside::Rejected => WhySetAsideDto::Rejected,
            WhySetAside::HandEdit => WhySetAsideDto::HandEdit,
            WhySetAside::Undo => WhySetAsideDto::Undo,
            WhySetAside::Redo => WhySetAsideDto::Redo,
            WhySetAside::Replaced => WhySetAsideDto::Replaced,
            WhySetAside::TrackChange => WhySetAsideDto::TrackChange,
            WhySetAside::ClipChange => WhySetAsideDto::ClipChange,
            WhySetAside::CutOff => WhySetAsideDto::CutOff,
            WhySetAside::Saved => WhySetAsideDto::Saved,
        }
    }
}

#[derive(Serialize)]
struct KindCountView {
    kind: &'static str,
    notes: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PickRowView {
    track_id: u32,
    picked: usize,
    name: String,
    notes: usize,
    kinds: Vec<KindCountView>,
    summary: String,
}

fn rows_of(proposal: &Proposal) -> Vec<PickRowView> {
    proposal.rows().iter().map(PickRowView::of).collect()
}

impl PickRowView {
    fn of(row: &PickedRow) -> Self {
        let changed = row.part.map(|part| &part.changed);
        PickRowView {
            track_id: row.track.0,
            picked: row.picked,
            name: row.name.to_string(),
            notes: changed.map_or(0, |changed| changed.notes),
            kinds: changed.map_or(Vec::new(), KindCountView::all_of),
            summary: row.part.map_or(String::new(), |part| part.summary.clone()),
        }
    }
}

impl SetAsideView {
    fn of(KeptNow { kept, can_bring_back }: &KeptNow) -> Self {
        let proposal = &kept.proposal;
        SetAsideView {
            id: proposal.id,
            why: kept.why.into(),
            picked_for_all: proposal.picked_for_every_track(),
            variations: proposal.variations.iter().map(VariationView::of).collect(),
            tracks: rows_of(proposal),
            cant_bring_back: can_bring_back.as_ref().err().map(BringBackError::shown),
        }
    }
}

impl KindCountView {
    fn all_of(changed: &Changed) -> Vec<Self> {
        changed.kinds.iter().map(|count| KindCountView { kind: count.kind.name, notes: count.notes }).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VariationView {
    label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProposedNote {
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
    lyric: String,
}

impl ProposalView {
    fn of(session: &Session) -> Option<Self> {
        let proposal = session.proposal()?;
        Some(Self {
            hearing: session.hearing().into(),
            not_applied: session.not_applied().map(str::to_string),
            id: proposal.id,
            variations: proposal.variations.iter().map(VariationView::of).collect(),
            picked_for_all: proposal.picked_for_every_track(),
            tracks: rows_of(proposal),
            parts: proposal.picked().into_iter().map(PartView::of).collect(),
        })
    }
}

impl VariationView {
    fn of(variation: &Variation) -> Self {
        VariationView { label: variation.label.clone() }
    }
}

impl PartView {
    fn of(part: &Part) -> Self {
        PartView {
            track_id: part.track.0,
            range: TickRange {
                start_tick: part.start_tick,
                end_tick: part.end_tick,
            },
            removed: part.removed.iter().copied().map(Into::into).collect(),
            added: part.added.iter().map(ProposedNote::of).collect(),
        }
    }
}

impl ProposedNote {
    fn of(note: &Note) -> Self {
        ProposedNote {
            pitch: note.pitch,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
            velocity: note.velocity,
            lyric: note.lyric.to_string(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TickRange {
    start_tick: u64,
    end_tick: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrackView {
    id: u32,
    name: String,
    sound: &'static str,
    sound_settings: Option<sound_settings_page::SoundSettingsDto>,
    glide_ms: u32,
    pan: i8,
    pan_curve: Vec<CurvePointView>,
    reverb_send: u8,
    reverb_send_curve: Vec<CurvePointView>,
    muted: bool,
    soloed: bool,
    volume: f32,
    volume_curve: Vec<CurvePointView>,
    shown_on_others: bool,
    shows_others: bool,
    folded: bool,
    plugin: Option<String>,
    plugin_sound: Option<String>,
    effects: Vec<String>,
    clips: Vec<ClipView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CurvePointView {
    tick: u64,
    value: f32,
    #[serde(skip_serializing_if = "saw_core::is_straight")]
    bend: f32,
}

impl CurvePointView {
    fn all_of(curve: &Curve) -> Vec<Self> {
        curve.points().iter().map(|point| CurvePointView { tick: point.tick, value: point.value, bend: point.bend }).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClipView {
    id: u32,
    name: String,
    start_tick: u64,
    length_ticks: u64,
    end_tick: u64,
    loop_end_tick: u64,
    offset_ticks: u64,
    kind: ClipKindView,
    waveform: Option<waveforms::WaveformView>,
    audio_reach_tick: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum ClipKindView {
    Midi,
    Audio,
    MissingAudio,
}

impl ClipKindView {
    fn of(clip: &Clip, missing: &MissingAudio) -> Self {
        match clip.content {
            ClipContent::Midi { .. } => ClipKindView::Midi,
            ClipContent::Audio(_) if missing.silences(clip) => ClipKindView::MissingAudio,
            ClipContent::Audio(_) => ClipKindView::Audio,
        }
    }
}

impl ClipView {
    fn of(project: &Project, on: ClipOnTimeline, missing: &MissingAudio) -> Self {
        ClipView {
            id: on.placement.clip.0,
            name: on.clip.name().to_string(),
            start_tick: on.placement.start_tick,
            length_ticks: on.clip.length_ticks,
            end_tick: on.heard.end,
            loop_end_tick: if on.repeats_heard.is_empty() { on.heard.end } else { on.repeats_heard.end },
            offset_ticks: offset_ticks_of(project, &on),
            kind: ClipKindView::of(on.clip, missing),
            waveform: waveforms::WaveformView::of(project, &on, missing),
            audio_reach_tick: project.end_its_audio_reaches(on.placement),
        }
    }
}

fn offset_ticks_of(project: &Project, on: &ClipOnTimeline) -> u64 {
    match on.clip.audio_source() {
        Some(source) => project.tick_at_frame(source.trimmed_frames, source.rate),
        None => on.placement.offset_ticks,
    }
}

impl TrackView {
    fn of(project: &Project, track: &Track, missing: &MissingAudio) -> Self {
        TrackView {
            id: track.id.0,
            name: track.name.clone(),
            sound: track.kind.word(),
            sound_settings: track.sound_settings().map(Into::into),
            glide_ms: track.glide_time.ms(),
            pan: track.pan.towards_the_right(),
            pan_curve: CurvePointView::all_of(&track.automation.pan),
            reverb_send: track.reverb_send.percent(),
            reverb_send_curve: CurvePointView::all_of(&track.automation.reverb_send),
            muted: track.muted,
            soloed: track.soloed,
            volume: track.volume,
            volume_curve: CurvePointView::all_of(&track.automation.volume),
            shown_on_others: track.shown_on_others,
            shows_others: track.shows_others,
            folded: track.folded,
            plugin: track.instrument.as_ref().map(|plugin| plugin.id.clone()),
            plugin_sound: track.instrument.as_ref().and_then(saw_core::PluginRef::sound_name),
            effects: track.effects.iter().map(|effect| effect.id.clone()).collect(),
            clips: project.clips_on(track).into_iter().map(|on| ClipView::of(project, on, missing)).collect(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SoundView {
    id: &'static str,
    name: &'static str,
    kit: bool,
    one_note_at_a_time: bool,
    low_pitch: u8,
    high_pitch: u8,
    defaults: Option<sound_settings_page::SoundSettingsDto>,
}

impl SoundView {
    fn of(sound: &Sound) -> Self {
        let (low_pitch, high_pitch) = sound.home_range();
        SoundView {
            id: sound.id(),
            name: sound.track_name(),
            kit: sound.is_kit(),
            one_note_at_a_time: sound.plays_one_note_at_a_time(),
            low_pitch,
            high_pitch,
            defaults: sound.default_settings().map(Into::into),
        }
    }
}

#[derive(Serialize)]
struct PadView {
    pitch: u8,
    name: &'static str,
}

impl PadView {
    fn of(pad: &Pad) -> Self {
        PadView {
            pitch: pad.pitch(),
            name: pad.name(),
        }
    }
}

#[derive(Serialize)]
struct KindOfChangeView {
    kind: &'static str,
    wording: &'static str,
}

impl KindOfChangeView {
    fn of(kind: &KindOfChange) -> Self {
        KindOfChangeView {
            kind: kind.name,
            wording: kind.wording,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TrackSettingDto {
    Muted { on: bool },
    Soloed { on: bool },
    Volume { volume: f32 },
    ShownOnOthers { on: bool },
    ShowsOthers { on: bool },
    Folded { on: bool },
}

impl From<TrackSettingDto> for TrackSetting {
    fn from(dto: TrackSettingDto) -> Self {
        match dto {
            TrackSettingDto::Muted { on } => TrackSetting::Muted(on),
            TrackSettingDto::Soloed { on } => TrackSetting::Soloed(on),
            TrackSettingDto::Volume { volume } => TrackSetting::Volume(volume),
            TrackSettingDto::ShownOnOthers { on } => TrackSetting::ShownOnOthers(on),
            TrackSettingDto::ShowsOthers { on } => TrackSetting::ShowsOthers(on),
            TrackSettingDto::Folded { on } => TrackSetting::Folded(on),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NoteView {
    clip_id: u32,
    note_id: u32,
    track_id: u32,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
    lyric: String,
}

impl NoteView {
    fn of(note: &TimelineNote) -> Self {
        NoteView {
            clip_id: note.id.clip.0,
            note_id: note.id.note.0,
            track_id: note.track.0,
            pitch: note.pitch,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
            velocity: note.velocity,
            lyric: note.lyric.to_string(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RepeatView {
    clip_id: u32,
    track_id: u32,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
}

impl RepeatView {
    fn of(note: &TimelineNote) -> Self {
        RepeatView {
            clip_id: note.id.clip.0,
            track_id: note.track.0,
            pitch: note.pitch,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
            velocity: note.velocity,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct TimeSignatureDto {
    numerator: u8,
    denominator: u8,
}

impl ProjectView {
    fn of(session: &Session) -> Self {
        let project = session.project();
        let ts = project.time_signature();
        let (start_tick, end_tick) = project.loop_range();
        Self {
            tempo_bpm: project.tempo_bpm(),
            time_signature: TimeSignatureDto {
                numerator: ts.numerator,
                denominator: ts.denominator,
            },
            ticks_per_beat: ts.ticks_per_beat(),
            ticks_per_bar: ts.ticks_per_bar(),
            length_bars: project.length_bars(),
            length_ticks: project.length_ticks(),
            cycle_range: TickRange {
                start_tick,
                end_tick,
            },
            cycle_on: project.cycling().is_on(),
            key: project.key().map(Into::into),
            tracks: project.tracks().iter().map(|track| TrackView::of(project, track, session.audio_missing())).collect(),
            others_shown: project.others_shown(),
            clips_shown: project.clips_shown(),
            sound_menus: project.sound_menus(),
            grid_ticks: project.grid().ticks(),
            toolbar_hidden: project.toolbar_hidden().to_vec(),
            track_heads: project.track_heads(),
            record_input: project.record_input(),
            key_snap: project.key_snap(),
            metronome_on: project.metronome().is_on(),
            count_in_on: project.count_in().is_on(),
            record_snap: project.record_snap(),
            master_volume: project.master_volume(),
            master_volume_curve: project.curve(Automated::MasterVolume).map(CurvePointView::all_of).unwrap_or_default(),
            reverb_size: project.reverb(ReverbPart::Size),
            reverb_mix: project.reverb(ReverbPart::Mix),
            rest_volume: REST_VOLUME,
            sounds: SOUNDS.iter().map(SoundView::of).collect(),
            pads: PADS.iter().map(PadView::of).collect(),
            kinds_of_change: KINDS_OF_CHANGE.iter().map(KindOfChangeView::of).collect(),
            track_id: project.tracks().first().map(|t| t.id.0),
            notes: project.timeline_notes().iter().map(NoteView::of).collect(),
            repeats: project.heard_notes().iter().filter(|heard| heard.repeat).map(|heard| RepeatView::of(&heard.note)).collect(),
            proposal: ProposalView::of(session),
            set_aside: session.set_aside_now().iter().map(SetAsideView::of).collect(),
            done_steps: session.done_step_ids(),
            redo_step: session.redo_step_id(),
            unsaved: session.has_unsaved_changes(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct NoteRefDto {
    clip_id: u32,
    note_id: u32,
}

impl From<NoteRefDto> for NoteRef {
    fn from(r: NoteRefDto) -> Self {
        NoteRef {
            clip: ClipId(r.clip_id),
            note: NoteId(r.note_id),
        }
    }
}

impl From<NoteRef> for NoteRefDto {
    fn from(r: NoteRef) -> Self {
        NoteRefDto {
            clip_id: r.clip.0,
            note_id: r.note.0,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum CommandDto {
    AddNote {
        track_id: u32,
        pitch: u8,
        start_tick: u64,
        duration_ticks: u64,
        velocity: u8,
        #[serde(default)]
        lyric: String,
    },
    MoveNotes {
        notes: Vec<NoteRefDto>,
        delta_ticks: i64,
        delta_pitch: i32,
    },
    ResizeNotes {
        notes: Vec<NoteRefDto>,
        delta_ticks: i64,
    },
    DeleteNotes {
        notes: Vec<NoteRefDto>,
    },
    QuantiseNotes {
        notes: Vec<NoteRefDto>,
        step_ticks: u64,
    },
    SetVelocities {
        notes: Vec<NoteVelocityDto>,
    },
    SetLyrics {
        notes: Vec<NoteLyricDto>,
    },
    SetLength {
        bars: u32,
    },
    SetKey {
        key: Option<KeyDto>,
    },
    RenameTrack {
        track_id: u32,
        name: String,
    },
    RemoveTrack {
        track_id: u32,
    },
    MoveTrack {
        track_id: u32,
        place: usize,
    },
    SetTrackSound {
        track_id: u32,
        sound: String,
    },
    SetTrackPlugin {
        track_id: u32,
        plugin_id: Option<String>,
    },
    AddTrackEffect {
        track_id: u32,
        plugin_id: String,
    },
    RemoveTrackEffect {
        track_id: u32,
        place: usize,
    },
    SetTrackPan {
        track_id: u32,
        pan: i8,
    },
    SetTrackSend {
        track_id: u32,
        send: u8,
    },
    SetSoundSettings {
        track_id: u32,
        settings: Option<sound_settings_page::SoundSettingsDto>,
    },
    SetGlideTime {
        track_id: u32,
        ms: u64,
    },
    SetCycle {
        start_tick: u64,
        end_tick: u64,
    },
    SetCycling {
        on: bool,
    },
    SetTempo {
        bpm: f64,
    },
    SetMasterVolume {
        percent: u8,
    },
    SetReverb {
        part: ReverbPartDto,
        percent: u8,
    },
    SplitClip {
        clip_id: u32,
        bar: u32,
    },
    RenameClip {
        clip_id: u32,
        name: String,
    },
    DeleteClip {
        clip_id: u32,
    },
    MoveClip {
        clip_id: u32,
        start_tick: u64,
        #[serde(default)]
        to_track_id: Option<u32>,
    },
    DuplicateClip {
        clip_id: u32,
        start_tick: u64,
        #[serde(default)]
        to_track_id: Option<u32>,
    },
    ResizeClip {
        clip_id: u32,
        start_tick: u64,
        end_tick: u64,
    },
    LoopClip {
        clip_id: u32,
        end_tick: u64,
    },
    CreateClip {
        track_id: u32,
        start_tick: u64,
        end_tick: u64,
        name: String,
    },
    FillGaps {
        track_id: u32,
        start_tick: u64,
        end_tick: u64,
    },
    EditCurve {
        of: AutomatedDto,
        edit: CurveEditDto,
    },
}

#[derive(Deserialize)]
#[serde(tag = "setting", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum AutomatedDto {
    Volume { track_id: u32 },
    Pan { track_id: u32 },
    ReverbSend { track_id: u32 },
    MasterVolume,
}

impl From<AutomatedDto> for Automated {
    fn from(dto: AutomatedDto) -> Self {
        match dto {
            AutomatedDto::Volume { track_id } => Automated::Volume(TrackId(track_id)),
            AutomatedDto::Pan { track_id } => Automated::Pan(TrackId(track_id)),
            AutomatedDto::ReverbSend { track_id } => Automated::ReverbSend(TrackId(track_id)),
            AutomatedDto::MasterVolume => Automated::MasterVolume,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum CurveEditDto {
    Add { tick: u64, value: f32 },
    Move { from_tick: u64, from_which: WhichDto, tick: u64, value: f32 },
    MoveOnto { from_tick: u64, from_which: WhichDto, onto_tick: u64, onto_which: WhichDto, value: f32 },
    Delete { tick: u64, which: WhichDto },
    MoveSeveral { points: Vec<PointNamedDto>, by_ticks: i64, by_value: f32 },
    DeleteSeveral { points: Vec<PointNamedDto> },
    Bend { tick: u64, which: WhichDto, bend: f32 },
    Write { points: Vec<CurvePointDto> },
    Clear,
}

#[derive(Deserialize)]
struct PointNamedDto {
    tick: u64,
    which: WhichDto,
}

#[derive(Deserialize)]
struct CurvePointDto {
    tick: u64,
    value: f32,
    #[serde(default)]
    bend: f32,
}

fn named(points: Vec<PointNamedDto>) -> Vec<(u64, Which)> {
    points.into_iter().map(|point| (point.tick, point.which.into())).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum WhichDto {
    First,
    Second,
}

impl From<WhichDto> for Which {
    fn from(dto: WhichDto) -> Self {
        match dto {
            WhichDto::First => Which::First,
            WhichDto::Second => Which::Second,
        }
    }
}

impl From<CurveEditDto> for CurveEdit {
    fn from(dto: CurveEditDto) -> Self {
        match dto {
            CurveEditDto::Add { tick, value } => CurveEdit::Add { tick, value },
            CurveEditDto::Move { from_tick, from_which, tick, value } => CurveEdit::Move { from_tick, from_which: from_which.into(), tick, value },
            CurveEditDto::MoveOnto { from_tick, from_which, onto_tick, onto_which, value } => {
                CurveEdit::MoveOnto { from_tick, from_which: from_which.into(), onto_tick, onto_which: onto_which.into(), value }
            }
            CurveEditDto::Delete { tick, which } => CurveEdit::Delete { tick, which: which.into() },
            CurveEditDto::MoveSeveral { points, by_ticks, by_value } => CurveEdit::MoveSeveral { points: named(points), by_ticks, by_value },
            CurveEditDto::DeleteSeveral { points } => CurveEdit::DeleteSeveral { points: named(points) },
            CurveEditDto::Bend { tick, which, bend } => CurveEdit::Bend { tick, which: which.into(), bend },
            CurveEditDto::Write { points } => {
                CurveEdit::Write { points: points.into_iter().map(|point| AutomationPoint { tick: point.tick, value: point.value, bend: point.bend }).collect() }
            }
            CurveEditDto::Clear => CurveEdit::Clear,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NoteVelocityDto {
    #[serde(flatten)]
    note: NoteRefDto,
    velocity: u8,
}

#[derive(Deserialize)]
struct NoteLyricDto {
    #[serde(flatten)]
    note: NoteRefDto,
    lyric: String,
}

fn lyric_of(text: &str) -> Result<Lyric, String> {
    Lyric::new(text).map_err(|refused| refused.to_string())
}

fn refs(notes: Vec<NoteRefDto>) -> Vec<NoteRef> {
    notes.into_iter().map(Into::into).collect()
}

impl TryFrom<CommandDto> for Command {
    type Error = String;

    fn try_from(dto: CommandDto) -> Result<Self, String> {
        Ok(match dto {
            CommandDto::AddNote {
                track_id,
                pitch,
                start_tick,
                duration_ticks,
                velocity,
                lyric,
            } => Command::AddNote {
                track: TrackId(track_id),
                pitch,
                start_tick,
                duration_ticks,
                velocity,
                lyric: lyric_of(&lyric)?,
            },
            CommandDto::MoveNotes {
                notes,
                delta_ticks,
                delta_pitch,
            } => Command::MoveNotes {
                notes: refs(notes),
                delta_ticks,
                delta_pitch,
            },
            CommandDto::ResizeNotes { notes, delta_ticks } => Command::ResizeNotes {
                notes: refs(notes),
                delta_ticks,
            },
            CommandDto::DeleteNotes { notes } => Command::DeleteNotes { notes: refs(notes) },
            CommandDto::QuantiseNotes { notes, step_ticks } => Command::QuantiseNotes {
                notes: refs(notes),
                step_ticks,
            },
            CommandDto::SetVelocities { notes } => Command::SetVelocities {
                notes: notes.into_iter().map(|n| (n.note.into(), n.velocity)).collect(),
            },
            CommandDto::SetLyrics { notes } => Command::SetLyrics {
                notes: notes.into_iter().map(|n| Ok((n.note.into(), lyric_of(&n.lyric)?))).collect::<Result<_, String>>()?,
            },
            CommandDto::SetLength { bars } => Command::SetLength { bars },
            CommandDto::SetCycle { start_tick, end_tick } => Command::SetLoop { start_tick, end_tick },
            CommandDto::SetCycling { on } => Command::SetCycling { cycling: Cycling::on_if(on) },
            CommandDto::SetTempo { bpm } => Command::SetTempo { bpm },
            CommandDto::SetMasterVolume { percent } => Command::SetMasterVolume { percent },
            CommandDto::SetReverb { part, percent } => Command::SetReverb { part: part.into(), percent },
            CommandDto::RenameTrack { track_id, name } => Command::RenameTrack {
                track: TrackId(track_id),
                name,
            },
            CommandDto::RemoveTrack { track_id } => Command::RemoveTrack {
                track: TrackId(track_id),
            },
            CommandDto::MoveTrack { track_id, place } => Command::MoveTrack { track: TrackId(track_id), place },
            CommandDto::SetTrackSound { track_id, sound } => Command::SetTrackSound {
                track: TrackId(track_id),
                sound: sound_called(&sound)?,
            },
            CommandDto::SetTrackPlugin { track_id, plugin_id } => Command::SetTrackInstrument {
                track: TrackId(track_id),
                instrument: plugin_id.map(|id| saw_core::PluginRef { id, state: Vec::new() }),
            },
            CommandDto::AddTrackEffect { track_id, plugin_id } => Command::AddTrackEffect {
                track: TrackId(track_id),
                effect: saw_core::PluginRef { id: plugin_id, state: Vec::new() },
            },
            CommandDto::RemoveTrackEffect { track_id, place } => Command::RemoveTrackEffect { track: TrackId(track_id), place },
            CommandDto::SetGlideTime { track_id, ms } => Command::SetGlideTime { track: TrackId(track_id), ms },
            CommandDto::SetTrackPan { track_id, pan } => Command::SetTrackPan { track: TrackId(track_id), pan },
            CommandDto::SetTrackSend { track_id, send } => Command::SetTrackSend { track: TrackId(track_id), send },
            CommandDto::SetSoundSettings { track_id, settings } => Command::SetSoundSettings {
                track: TrackId(track_id),
                settings: settings.map(Into::into),
            },
            CommandDto::SplitClip { clip_id, bar } => Command::SplitClip { clip: ClipId(clip_id), bar },
            CommandDto::RenameClip { clip_id, name } => Command::RenameClip { clip: ClipId(clip_id), name },
            CommandDto::DeleteClip { clip_id } => Command::DeleteClip { clip: ClipId(clip_id) },
            CommandDto::MoveClip { clip_id, start_tick, to_track_id } => Command::MoveClip {
                clip: ClipId(clip_id),
                start_tick,
                to_track: to_track_id.map(TrackId),
            },
            CommandDto::DuplicateClip { clip_id, start_tick, to_track_id } => Command::DuplicateClip {
                clip: ClipId(clip_id),
                start_tick,
                to_track: to_track_id.map(TrackId),
            },
            CommandDto::ResizeClip { clip_id, start_tick, end_tick } => Command::ResizeClip {
                clip: ClipId(clip_id),
                start_tick,
                end_tick,
            },
            CommandDto::LoopClip { clip_id, end_tick } => Command::LoopClip { clip: ClipId(clip_id), end_tick },
            CommandDto::CreateClip { track_id, start_tick, end_tick, name } => Command::CreateClip {
                track: TrackId(track_id),
                start_tick,
                end_tick,
                name,
            },
            CommandDto::FillGaps { track_id, start_tick, end_tick } => Command::FillGaps {
                track: TrackId(track_id),
                start_tick,
                end_tick,
            },
            CommandDto::EditCurve { of, edit } => Command::EditCurve { of: of.into(), edit: edit.into() },
            CommandDto::SetKey { key: None } => Command::SetKey { key: None },
            CommandDto::SetKey {
                key: Some(KeyDto { root, scale }),
            } => {
                let key = Key::named(root, &scale).map_err(|e| e.to_string())?;
                Command::SetKey { key: Some(key) }
            }
        })
    }
}

fn commands_read(commands: Vec<CommandDto>) -> Result<Vec<Command>, String> {
    commands.into_iter().map(Command::try_from).collect()
}

#[derive(Serialize)]
struct EditResult {
    project: ProjectView,
    notes: Vec<NoteRefDto>,
}

pub(crate) fn track_of(project: &Project, track: TrackId) -> Option<&Track> {
    project.tracks().iter().find(|there| there.id == track)
}

fn lock<'a, T>(mutex: &'a Mutex<T>, name: &str) -> Result<MutexGuard<'a, T>, String> {
    mutex.lock().map_err(|_| format!("{name} lock poisoned"))
}

#[tauri::command]
fn toggle_playback(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let answer = lock(&state.engine, "engine").and_then(|mut engine| what_the_toggle_answers(engine.toggle()));
    if let Err(words) = &answer {
        eprintln!("play or stop: {words}");
    }
    answer
}

fn what_the_toggle_answers(sent: Sent) -> Result<(), String> {
    match sent {
        Sent::Queued => Ok(()),
        Sent::Stalled => Err("the audio thread has not run for a second or more, so the sound output may have stopped".to_string()),
    }
}

#[tauri::command]
fn seek(state: tauri::State<'_, AppState>, tick: u64) -> Result<(), String> {
    let frame = lock(&state.session, "session")?
        .project()
        .frame_at_tick(tick, state.sample_rate);
    lock(&state.engine, "engine")?.seek(frame);
    Ok(())
}

#[tauri::command]
fn get_project(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    Ok(ProjectView::of(&*lock(&state.session, "session")?))
}

fn with_the_switch_of(old: &Session, mut new: Session) -> Session {
    new.set_mix_changes_undoable(old.mix_changes_are_undo_steps());
    new
}

fn replace_session(state: &AppState, replacement: Session, folder: Option<PathBuf>, audio: AudioPool) -> Result<ProjectView, String> {
    let (view, starts) = {
        let mut session = lock(&state.session, "session")?;
        let mut where_saved = lock(&state.where_saved, "where saved")?;
        let mut plugins = lock(&state.plugins, "plugins")?;
        lock(&state.engine, "engine")?.stop();
        let mut for_the_engine = ForTheEngine::default();
        let starts = plugins.planned(replacement.project(), &mut for_the_engine);
        let mut engine = lock(&state.engine, "engine")?;
        let mut takes = lock(&state.takes, "takes")?;
        let mut voice = lock(&state.voice, "voice")?;
        let mut pool = lock(&state.audio, "audio")?;
        let mut picks = lock(&state.audio_picks, "audio picks")?;
        *session = with_the_switch_of(&session, replacement);
        *where_saved = WhereSaved::from(folder);
        state.opened.fetch_add(1, Ordering::SeqCst);
        state.keys.take_ended();
        *takes = takes::Takes::default();
        voice.drop_the_take();
        engine.stop();
        for_the_engine.handed_to(&mut *engine);
        engine.load(sequence_of(&session, &audio, state.sample_rate));
        engine.metronome(session.project().metronome());
        engine.seek(0);
        *pool = audio;
        *picks = importing::AudioPicks::default();
        (ProjectView::of(&session), starts)
    };
    if starts.is_empty() {
        return Ok(view);
    }
    Ok(ProjectView::of(&*handed_over(state, starts.started())?))
}

#[tauri::command]
fn new_project(state: tauri::State<'_, AppState>, time_signature: TimeSignatureDto) -> Result<ProjectView, String> {
    made_new(&state, Project::empty(time_signature.asked()?))
}

fn made_new(state: &AppState, project: Project) -> Result<ProjectView, String> {
    let project = layouts::with_the_layout_of(&*lock(&state.session, "session")?, project);
    replace_session(state, Session::new(project), None, AudioPool::new(state.sample_rate))
}

impl TimeSignatureDto {
    fn asked(self) -> Result<TimeSignature, String> {
        TimeSignature::try_new(self.numerator, self.denominator).map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn new_from_demo(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    made_new(&state, Project::demo())
}

#[derive(Debug, PartialEq)]
enum MenuChoice<'a> {
    FileItem(&'a str),
    Settings,
    CustomizeToolbar,
    TrackHead(track_heads::Part),
    Layout(layouts::LayoutChoice<'a>),
    Track(track_menu::TrackChoice<'a>),
    NotOurs,
}

fn menu_choice(id: &str) -> MenuChoice<'_> {
    if files::is_a_file_item(id) {
        MenuChoice::FileItem(id)
    } else if id == settings_window::MENU_ID {
        MenuChoice::Settings
    } else if id == toolbar::MENU_ID {
        MenuChoice::CustomizeToolbar
    } else if let Some(part) = track_heads::part_chosen_by(id) {
        MenuChoice::TrackHead(part)
    } else if let Some(choice) = layouts::layout_chosen_by(id) {
        MenuChoice::Layout(choice)
    } else if let Some(choice) = track_menu::track_choice_by(id) {
        MenuChoice::Track(choice)
    } else {
        MenuChoice::NotOurs
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match menu_choice(event.id().as_ref()) {
        MenuChoice::FileItem(id) => files::file_item_chosen(app, id),
        MenuChoice::Settings => settings_window::settings_chosen(app),
        MenuChoice::CustomizeToolbar => toolbar::customize_toolbar_chosen(app),
        MenuChoice::TrackHead(part) => track_heads::part_chosen(app, part),
        MenuChoice::Layout(choice) => layouts::layout_chosen(app, choice),
        MenuChoice::Track(choice) => track_menu::track_chosen(app, choice),
        MenuChoice::NotOurs => {}
    }
}

fn app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::default(app)?;
    files::add_file_items(app, &menu)?;
    settings_window::add_settings_item(app, &menu)?;
    track_heads::add_track_heads_menu(app, &menu)?;
    toolbar::add_customize_toolbar_item(app, &menu)?;
    layouts::add_layouts_menu(app, &menu)?;
    track_menu::add_track_menu(app, &menu)?;
    Ok(menu)
}

fn sequence_of(session: &Session, audio: &AudioPool, sample_rate: u32) -> Sequence {
    let audible = session.audible();
    let regions = audio_regions(&audible, sample_rate, |id| audio.buffer(id));
    Sequence::from_project_with_audio(&audible, sample_rate, &regions)
}

pub(crate) fn play_session<'a>(state: &'a AppState, session: MutexGuard<'a, Session>) -> Result<MutexGuard<'a, Session>, String> {
    let starts = loaded(state, &session, |plugins, engine| plugins.planned(session.project(), engine))?;
    if starts.is_empty() {
        return Ok(session);
    }
    drop(session);
    handed_over(state, starts.started())
}

pub(crate) fn handed_over(state: &AppState, started: helper_starts::Started) -> Result<MutexGuard<'_, Session>, String> {
    let session = lock(&state.session, "session")?;
    loaded(state, &session, |plugins, engine| plugins.handed_over(session.project(), started, engine))?;
    Ok(session)
}

fn loaded<R>(state: &AppState, session: &Session, helpers: impl FnOnce(&mut plugin_helpers::PluginHelpers, &mut ForTheEngine) -> R) -> Result<R, String> {
    let audio = lock(&state.audio, "audio")?.clone();
    let sequence = sequence_of(session, &audio, state.sample_rate);
    let mut plugins = lock(&state.plugins, "plugins")?;
    let mut for_the_engine = ForTheEngine::default();
    let made = helpers(&mut plugins, &mut for_the_engine);
    let mut engine = lock(&state.engine, "engine")?;
    for_the_engine.handed_to(&mut *engine);
    engine.load(sequence);
    Ok(made)
}

fn change(
    state: &AppState,
    change: impl FnOnce(&mut Session) -> Result<Vec<NoteRef>, CommandError>,
) -> Result<EditResult, String> {
    let mut session = lock(&state.session, "session")?;
    let outcome = change(&mut session);
    let session = play_session(state, session)?;
    EditResult::after(&session, outcome)
}

fn change_with_the_windows_settled(
    state: &AppState,
    change: impl FnOnce(&mut Session) -> Result<Vec<NoteRef>, CommandError>,
) -> Result<EditResult, String> {
    let mut session = lock(&state.session, "session")?;
    plugin_helpers::the_windows_settled_into(&mut session, &mut *lock(&state.plugins, "plugins")?);
    let outcome = change(&mut session);
    let session = play_session(state, session)?;
    EditResult::after(&session, outcome)
}

impl EditResult {
    fn after(session: &Session, outcome: Result<Vec<NoteRef>, CommandError>) -> Result<EditResult, String> {
        let touched = outcome.map_err(|e| e.to_string())?;
        Ok(EditResult {
            project: ProjectView::of(session),
            notes: touched.into_iter().map(Into::into).collect(),
        })
    }
}

#[tauri::command(async)]
fn apply_command(state: tauri::State<'_, AppState>, command: CommandDto) -> Result<EditResult, String> {
    let command = Command::try_from(command)?;
    change(&state, |session| session.edit(vec![command]))
}

fn sound_called(id: &str) -> Result<Sound, String> {
    Sound::with_id(id).ok_or_else(|| format!("there is no sound called \"{id}\""))
}

fn kind_called(word: &str) -> Result<TrackKind, String> {
    TrackKind::called(word).ok_or_else(|| format!("there is no sound called \"{word}\""))
}

#[tauri::command]
fn add_track(state: tauri::State<'_, AppState>, sound: String) -> Result<EditResult, String> {
    let kind = kind_called(&sound)?;
    change(&state, |session| {
        let added = track_added(session.project(), kind);
        session.edit(vec![added])
    })
}

fn track_added(project: &Project, kind: TrackKind) -> Command {
    let name = project.name_for_added_track();
    Command::AddTrack { name, kind }
}

#[tauri::command(async)]
fn duplicate_track(state: tauri::State<'_, AppState>, track_id: u32) -> Result<EditResult, String> {
    change_with_the_windows_settled(&state, |session| {
        let duplicated = track_duplicated(session.project(), TrackId(track_id));
        session.edit(vec![duplicated])
    })
}

fn track_duplicated(project: &Project, track: TrackId) -> Command {
    let name = copy_name(project, track);
    Command::DuplicateTrack { track, name }
}

fn copy_name(project: &Project, track: TrackId) -> String {
    track_of(project, track).map_or(String::new(), |t| project.next_copy_name(&t.name))
}

const AUDITION_VELOCITY: u8 = 100;

#[tauri::command]
fn audition_pad(state: tauri::State<'_, AppState>, pitch: u8) -> Result<(), String> {
    let pad = pad_written_as(pitch)?;
    lock(&state.engine, "engine")?.audition(pad, AUDITION_VELOCITY);
    Ok(())
}

fn pad_written_as(pitch: u8) -> Result<Pad, String> {
    Pad::at_pitch(pitch).ok_or_else(|| format!("no pad of the drum kit is written as pitch {pitch}"))
}

#[tauri::command]
fn set_track_setting(
    state: tauri::State<'_, AppState>,
    track_id: u32,
    setting: TrackSettingDto,
) -> Result<ProjectView, String> {
    track_setting_set(&state, TrackId(track_id), setting.into())
}

fn track_setting_set(state: &AppState, track: TrackId, setting: TrackSetting) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_track_setting(track, setting).map_err(|e| e.to_string())?;
    let session = play_session(state, session)?;
    Ok(ProjectView::of(&session))
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
enum ReverbPartDto {
    Size,
    Mix,
}

impl From<ReverbPartDto> for ReverbPart {
    fn from(part: ReverbPartDto) -> Self {
        match part {
            ReverbPartDto::Size => ReverbPart::Size,
            ReverbPartDto::Mix => ReverbPart::Mix,
        }
    }
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
enum LiveSettingDto {
    MasterVolume { percent: u8 },
    Reverb { part: ReverbPartDto, percent: u8 },
    #[serde(rename_all = "camelCase")]
    TrackPan { track_id: u32, pan: i8 },
    #[serde(rename_all = "camelCase")]
    TrackSend { track_id: u32, send: u8 },
    #[serde(rename_all = "camelCase")]
    SoundSettings { track_id: u32, settings: Option<sound_settings_page::SoundSettingsDto> },
}

impl From<LiveSettingDto> for LiveSetting {
    fn from(setting: LiveSettingDto) -> Self {
        match setting {
            LiveSettingDto::MasterVolume { percent } => LiveSetting::MasterVolume { percent },
            LiveSettingDto::Reverb { part, percent } => LiveSetting::Reverb { part: part.into(), percent },
            LiveSettingDto::TrackPan { track_id, pan } => LiveSetting::TrackPan { track: TrackId(track_id), pan },
            LiveSettingDto::TrackSend { track_id, send } => LiveSetting::TrackSend { track: TrackId(track_id), send },
            LiveSettingDto::SoundSettings { track_id, settings } => LiveSetting::SoundSettings {
                track: TrackId(track_id),
                settings: settings.map(Into::into),
            },
        }
    }
}

fn dragged(session: &mut Session, setting: LiveSettingDto) -> Result<ProjectView, String> {
    session.drag(setting.into()).map_err(|e| e.to_string())?;
    Ok(ProjectView::of(session))
}

fn drag_ended(session: &mut Session) -> ProjectView {
    session.end_drag();
    ProjectView::of(session)
}

#[tauri::command]
fn drag_setting(state: tauri::State<'_, AppState>, setting: LiveSettingDto) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    let view = dragged(&mut session, setting);
    drop(play_session(&state, session)?);
    view
}

#[tauri::command]
fn end_drag(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    let view = drag_ended(&mut session);
    drop(play_session(&state, session)?);
    Ok(view)
}

#[tauri::command]
fn set_others_shown(app: AppHandle, state: tauri::State<'_, AppState>, shown: bool) -> Result<ProjectView, String> {
    layouts::kept_as_last_used(&app, &state, others_shown_set(&state, shown))
}

fn others_shown_set(state: &AppState, shown: bool) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_others_shown(shown);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_record_input(state: tauri::State<'_, AppState>, input: RecordInput) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_record_input(input);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_key_snap(state: tauri::State<'_, AppState>, on: bool) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_key_snap(on);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_metronome(state: tauri::State<'_, AppState>, on: bool) -> Result<ProjectView, String> {
    metronome_set(&state, Metronome::on_if(on))
}

fn metronome_set(state: &AppState, metronome: Metronome) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_metronome(metronome);
    lock(&state.engine, "engine")?.metronome(metronome);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_count_in(state: tauri::State<'_, AppState>, on: bool) -> Result<ProjectView, String> {
    count_in_set(&state, CountInSwitch::on_if(on))
}

#[tauri::command]
fn set_record_snap(state: tauri::State<'_, AppState>, on: bool) -> Result<ProjectView, String> {
    record_snap_set(&state, on)
}

fn record_snap_set(state: &AppState, on: bool) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_record_snap(on);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_clips_shown(app: AppHandle, state: tauri::State<'_, AppState>, shown: bool) -> Result<ProjectView, String> {
    layouts::kept_as_last_used(&app, &state, clips_shown_set(&state, shown))
}

fn clips_shown_set(state: &AppState, shown: bool) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_clips_shown(shown);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_sound_menus(app: AppHandle, state: tauri::State<'_, AppState>, shown: bool) -> Result<ProjectView, String> {
    layouts::kept_as_last_used(&app, &state, sound_menus_set(&state, shown))
}

fn sound_menus_set(state: &AppState, shown: bool) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_sound_menus(shown);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_grid(state: tauri::State<'_, AppState>, ticks: u64) -> Result<ProjectView, String> {
    grid_set(&state, ticks)
}

fn grid_set(state: &AppState, ticks: u64) -> Result<ProjectView, String> {
    let grid = Grid::of_ticks(ticks).ok_or_else(|| format!("{ticks} ticks is not a Grid step"))?;
    let mut session = lock(&state.session, "session")?;
    session.set_grid(grid);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_grid_step(state: tauri::State<'_, AppState>, step: u64) {
    keep_grid_step(&state, step);
}

fn keep_grid_step(state: &AppState, step: u64) {
    state.grid_step_sent.store(step, Ordering::Relaxed);
}

fn grid_step_sent(state: &AppState) -> Option<u64> {
    Some(state.grid_step_sent.load(Ordering::Relaxed)).filter(|step| *step > 0)
}

fn count_in_set(state: &AppState, count_in: CountInSwitch) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_count_in(count_in);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn mic_name(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(lock(&state.voice, "voice")?.mic_name())
}

#[tauri::command]
fn scales() -> Vec<ScaleView> {
    SCALES.iter().map(|scale| ScaleView { id: scale.id, name: scale.name }).collect()
}

#[tauri::command(async)]
fn apply_commands(state: tauri::State<'_, AppState>, commands: Vec<CommandDto>) -> Result<EditResult, String> {
    let commands = commands_read(commands)?;
    change(&state, |session| session.edit(commands))
}

#[tauri::command(async)]
fn undo(state: tauri::State<'_, AppState>) -> Result<EditResult, String> {
    change(&state, |session| Ok(session.undo()?.unwrap_or_default()))
}

#[tauri::command(async)]
fn redo(state: tauri::State<'_, AppState>) -> Result<EditResult, String> {
    change(&state, |session| Ok(session.redo()?.unwrap_or_default()))
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum HandStepDto {
    Command { command: CommandDto },
    Commands { commands: Vec<CommandDto> },
    Undo,
    Redo,
    UndoStep { step: u64 },
    AddTrack { sound: String },
    DuplicateTrack { track_id: u32 },
    ImportAudio { pick: u32, track_id: Option<u32>, bar: u32 },
}

fn hand_step(project: &Project, picks: &importing::AudioPicks, step: HandStepDto) -> Result<HandStep, String> {
    Ok(match step {
        HandStepDto::Command { command } => HandStep::Edit(vec![Command::try_from(command)?]),
        HandStepDto::Commands { commands } => HandStep::Edit(commands_read(commands)?),
        HandStepDto::Undo => HandStep::Undo,
        HandStepDto::Redo => HandStep::Redo,
        HandStepDto::UndoStep { step } => HandStep::UndoStep(step),
        HandStepDto::AddTrack { sound } => HandStep::Edit(vec![track_added(project, kind_called(&sound)?)]),
        HandStepDto::DuplicateTrack { track_id } => HandStep::Edit(vec![track_duplicated(project, TrackId(track_id))]),
        HandStepDto::ImportAudio { pick, track_id, bar } => {
            HandStep::Edit(vec![project.audio_placed(track_id.map(TrackId), bar, importing::waiting(picks, pick)?).map_err(|e| e.to_string())?])
        }
    })
}

#[tauri::command]
fn would_set_aside(state: tauri::State<'_, AppState>, step: HandStepDto) -> Result<bool, String> {
    let session = lock(&state.session, "session")?;
    let step = hand_step(session.project(), &*lock(&state.audio_picks, "audio picks")?, step)?;
    Ok(session.would_set_aside(&step))
}

#[tauri::command(async)]
fn undo_step(state: tauri::State<'_, AppState>, step: u64) -> Result<StepUndoResult, String> {
    let mut undone = false;
    let edit = change(&state, |session| {
        undone = session.undo_step(step)?;
        Ok(Vec::new())
    })?;
    Ok(StepUndoResult { edit, undone })
}

#[derive(Serialize)]
struct StepUndoResult {
    #[serde(flatten)]
    edit: EditResult,
    undone: bool,
}

const KEYCHAIN_SERVICE: &str = "com.saw.app";
const KEYCHAIN_ACCOUNT: &str = "anthropic-api-key";
const KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

#[tauri::command]
fn get_api_key() -> Result<Option<String>, String> {
    api_key_read(get_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT))
}

fn api_key_read(read: Result<Vec<u8>, security_framework::base::Error>) -> Result<Option<String>, String> {
    match read {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| "the stored API key is not text".to_string()),
        Err(e) if e.code() == KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND => Ok(None),
        Err(e) => Err(format!("could not read the API key from the Keychain: {e}")),
    }
}

#[tauri::command]
fn set_api_key(key: String) -> Result<(), String> {
    let key = api_key_to_save(&key)?;
    set_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, key.as_bytes())
        .map_err(|e| format!("could not save the API key to the Keychain: {e}"))
}

fn api_key_to_save(key: &str) -> Result<&str, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("the API key is empty".to_string());
    }
    Ok(key)
}

fn output_words(info: &OutputInfo) -> String {
    format!(
        "audio output: {} @ {} Hz, {} ch, buffer {}",
        info.device_name, info.sample_rate, info.channels, info.buffer_size
    )
}

fn launch_project() -> Project {
    Project::empty(TimeSignature::new(4, 4))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (mut handle, info) = start_default_output().expect("failed to start audio output");
    eprintln!("{}", output_words(&info));

    let project = launch_project();
    handle.load(Sequence::from_project(&project, info.sample_rate));
    let live_keys = handle.take_live_keys().expect("the live keys are handed out once, here");
    let recorded = handle.take_recorded().expect("the recorded notes are handed out once, here");
    let (keys, keyboards) = keyboard::open_keyboards(live_keys);

    let state = AppState {
        engine: Arc::new(Mutex::new(handle)),
        keys,
        keyboards: Mutex::new(keyboards),
        session: Arc::new(Mutex::new(Session::new(project))),
        where_saved: Arc::new(Mutex::new(WhereSaved::NotYet)),
        opened: Arc::default(),
        outside_apps: Mutex::new(None),
        launch_notice: Mutex::new(None),
        voice: Mutex::new(humming::Voice::from(Box::new(DefaultMic::default()))),
        takes: Mutex::default(),
        recorder: Mutex::new(recorder::Gathering::from(recorded)),
        dictation: Mutex::new(dictation::Dictation::from(Box::new(apple_speech::AppleSpeech), Box::new(DefaultMic::default()))),
        editor: Arc::default(),
        audio: Mutex::new(AudioPool::new(info.sample_rate)),
        audio_picks: Mutex::default(),
        exporting: Arc::default(),
        grid_step_sent: AtomicU64::default(),
        plugins: Arc::new(Mutex::new(plugin_helpers::PluginHelpers::new(plugin_tracks::live_helper_start(info.sample_rate)))),
        scan: Arc::default(),
        find: plugin_tracks::plugins_installed(),
        sample_rate: info.sample_rate,
    };
    let engine = Arc::clone(&state.engine);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .manage(quit::MacosQuitState::default())
        .manage(quit::QuitPromptState::default())
        .menu(app_menu)
        .on_menu_event(on_menu_event)
        .on_window_event(quit::on_window_event)
        .setup(move |app| {
            layouts::start_as_kept(app.handle(), launch_project());
            mix_undo::start_as_kept(app.handle());
            click::start_as_kept(app.handle());
            theme::start_as_kept(app.handle());
            quit::answer_macos_quit_requests(app.handle());
            files::reopen_last_project(app.handle(), &app.state::<AppState>());
            reporter::spawn_engine_reporter(app.handle().clone(), engine);
            recorder::spawn_recorder(app.handle().clone());
            keyboard::spawn_keyboard_watcher(app.handle().clone());
            dictating::spawn_dictation_listener(app.handle().clone());
            plugin_tracks::spawn_plugin_watcher(app.handle().clone());
            plugin_tracks::spawn_plugin_key_watcher(app.handle().clone());
            plugin_tracks::start_scan(app.handle());
            outside_apps::start_as_kept(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            toggle_playback,
            plugin_tracks::restart_plugin,
            plugin_tracks::open_plugin_window,
            plugin_tracks::open_effect_window,
            leaving::settle_before_leaving,
            plugin_tracks::plugins,
            plugin_tracks::rescan_plugins,
            recorder::record,
            dictating::start_dictation,
            dictating::stop_dictation,
            seek,
            get_project,
            new_project,
            new_from_demo,
            files::project_name,
            files::save_project,
            exporting::export_to_logic,
            files::open_saved_project,
            importing::pick_audio,
            importing::import_audio,
            waveforms::audio_peaks,
            files::load_chat,
            files::save_chat,
            files::load_lyrics,
            files::launch_notice,
            files::set_window_title,
            quit::quit,
            quit::call_off_quit,
            quit::quit_prompt_shown,
            asking::asking_before_discarding,
            asking::set_asking_before_discarding,
            mix_undo::undoing_claudes_mix_changes,
            mix_undo::set_undoing_claudes_mix_changes,
            click::click_sound,
            click::set_click_sound,
            click::try_the_click,
            track_heads::set_track_heads,
            track_heads::tick_track_heads,
            track_menu::show_track_menu,
            layouts::save_layout_as,
            layouts::apply_layout,
            layouts::update_layout,
            layouts::delete_layout,
            theme::theme,
            theme::set_theme,
            outside_apps::connect::ai_apps,
            outside_apps::connect::set_letting_ai_apps_connect,
            outside_apps::connect::take_back_ai_app,
            outside_apps::connect::install_in_claude_desktop,
            scales,
            set_track_setting,
            drag_setting,
            end_drag,
            set_others_shown,
            set_record_input,
            set_key_snap,
            set_metronome,
            set_count_in,
            set_record_snap,
            set_clips_shown,
            set_sound_menus,
            set_grid,
            toolbar::set_toolbar_hidden,
            set_grid_step,
            mic_name,
            add_track,
            duplicate_track,
            audition_pad,
            keyboard::track_showing,
            keyboard::keyboards,
            apply_command,
            apply_commands,
            undo,
            redo,
            undo_step,
            would_set_aside,
            tools::set_project,
            tools::read_region,
            tools::tool_request,
            tools::chat_context,
            editor_route::answer_editor,
            tools::clip_at,
            tools::notes_starting_in,
            tools::notes_named,
            tools::selection_in_words,
            tools::change_track,
            tools::change_clip,
            tools::write_notes,
            tools::copy_bars,
            tools::copy_notes,
            tools::mix_track,
            tools::transform_notes,
            tools::put_words_on_notes,
            tools::accept_proposal,
            tools::reject_proposal,
            tools::bring_back,
            tools::claude_brings_back,
            tools::claude_may_change,
            tools::list_set_aside,
            tools::set_hearing,
            tools::pick_variation,
            tools::pick_variation_named,
            get_api_key,
            set_api_key
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{DEMO_BAR_1_REWRITE, demo_session, edit_result, keys_of, note, page_json, rewrite_bar_1};
    use saw_core::{Clip, ClipPlacement, NotesWrite, TrackChange, Transform, TransformTarget};

    fn edit(json: &str) -> Result<Command, String> {
        Command::try_from(serde_json::from_str::<CommandDto>(json).expect("the page's words for an edit"))
    }

    fn live(json: &str) -> LiveSettingDto {
        serde_json::from_str(json).expect("the page's words for a live setting")
    }

    #[test]
    fn the_master_volume_set_by_hand_reaches_the_core_as_one_undo_step() {
        let mut session = demo_session();

        session.edit(vec![edit(r#"{"type":"setMasterVolume","percent":70}"#).unwrap()]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["masterVolume"], 70);
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn the_master_volumes_live_change_and_the_drags_end_reach_the_core() {
        let mut session = demo_session();

        let mid_drag = page_json(dragged(&mut session, live(r#"{"type":"masterVolume","percent":40}"#)).unwrap());
        assert_eq!(mid_drag["masterVolume"], 40, "heard at once");
        assert_eq!(mid_drag["doneSteps"], serde_json::json!([]), "not yet a step");

        let ended = page_json(drag_ended(&mut session));
        assert_eq!(ended["masterVolume"], 40);
        assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(1), "the drag is one step");
        session.undo().unwrap();
        assert_eq!(session.project().master_volume(), 100);
    }

    #[test]
    fn a_live_master_volume_past_the_top_is_refused_with_the_cores_reason() {
        let mut session = demo_session();

        let refused = dragged(&mut session, live(r#"{"type":"masterVolume","percent":101}"#)).err().unwrap();

        assert!(refused.contains("cannot make it louder"), "{refused}");
    }

    #[test]
    fn the_reverbs_size_and_mix_set_by_hand_reach_the_core_each_as_one_undo_step() {
        let mut session = demo_session();

        session.edit(vec![edit(r#"{"type":"setReverb","part":"size","percent":80}"#).unwrap()]).unwrap();
        session.edit(vec![edit(r#"{"type":"setReverb","part":"mix","percent":30}"#).unwrap()]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!((&view["reverbSize"], &view["reverbMix"]), (&serde_json::json!(80), &serde_json::json!(30)));
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn each_reverb_sliders_live_change_and_the_drags_end_reach_the_core() {
        for (part, part_word, view_key) in [(ReverbPart::Size, "size", "reverbSize"), (ReverbPart::Mix, "mix", "reverbMix")] {
            let mut session = demo_session();

            let mid_drag = page_json(dragged(&mut session, live(&format!(r#"{{"type":"reverb","part":"{part_word}","percent":70}}"#))).unwrap());
            assert_eq!(mid_drag[view_key], 70, "{part_word} heard at once");
            assert_eq!(mid_drag["doneSteps"], serde_json::json!([]), "not yet a step");

            let ended = page_json(drag_ended(&mut session));
            assert_eq!(ended[view_key], 70);
            assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(1), "the drag is one step");
            session.undo().unwrap();
            assert_eq!(session.project().reverb(part), 50);
        }
    }

    #[test]
    fn a_live_reverb_size_past_the_top_is_refused_with_the_cores_reason() {
        let mut session = demo_session();

        let refused = dragged(&mut session, live(r#"{"type":"reverb","part":"size","percent":101}"#)).err().unwrap();

        assert!(refused.contains("a large hall"), "{refused}");
    }

    #[test]
    fn a_tracks_pan_set_by_hand_reaches_the_core_as_one_undo_step() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id.0;

        session.edit(vec![edit(&format!(r#"{{"type":"setTrackPan","trackId":{track},"pan":-30}}"#)).unwrap()]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["tracks"][0]["pan"], -30);
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn a_pans_live_change_and_the_drags_end_reach_the_core() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id.0;

        let mid_drag = page_json(dragged(&mut session, live(&format!(r#"{{"type":"trackPan","trackId":{track},"pan":30}}"#))).unwrap());
        assert_eq!(mid_drag["tracks"][0]["pan"], 30, "heard at once");
        assert_eq!(mid_drag["doneSteps"], serde_json::json!([]), "not yet a step");

        let ended = page_json(drag_ended(&mut session));
        assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(1), "the drag is one step");
        session.undo().unwrap();
        assert_eq!(session.project().tracks()[0].pan.towards_the_right(), 0);
    }

    #[test]
    fn a_tracks_reverb_send_set_by_hand_reaches_the_core_as_one_undo_step() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id.0;

        session.edit(vec![edit(&format!(r#"{{"type":"setTrackSend","trackId":{track},"send":25}}"#)).unwrap()]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["tracks"][0]["reverbSend"], 25);
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn a_reverb_sends_live_change_and_the_drags_end_reach_the_core() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id.0;

        let mid_drag = page_json(dragged(&mut session, live(&format!(r#"{{"type":"trackSend","trackId":{track},"send":40}}"#))).unwrap());
        assert_eq!(mid_drag["tracks"][0]["reverbSend"], 40, "heard at once");
        assert_eq!(mid_drag["doneSteps"], serde_json::json!([]), "not yet a step");

        let ended = page_json(drag_ended(&mut session));
        assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(1), "the drag is one step");
        session.undo().unwrap();
        assert_eq!(session.project().tracks()[0].reverb_send.percent(), 0);
    }

    #[test]
    fn the_pages_words_for_each_edit_are_the_ones_read_here() {
        assert_eq!(
            edit(r#"{"type":"addNote","trackId":2,"pitch":60,"startTick":480,"durationTicks":240,"velocity":100}"#),
            Ok(Command::AddNote {
                track: TrackId(2),
                pitch: 60,
                start_tick: 480,
                duration_ticks: 240,
                velocity: 100,
                lyric: Lyric::NONE,
            })
        );
        assert_eq!(
            edit(r#"{"type":"moveNotes","notes":[{"clipId":1,"noteId":2},{"clipId":3,"noteId":4}],"deltaTicks":-120,"deltaPitch":-7}"#),
            Ok(Command::MoveNotes {
                notes: vec![note(1, 2), note(3, 4)],
                delta_ticks: -120,
                delta_pitch: -7,
            })
        );
        assert_eq!(
            edit(r#"{"type":"resizeNotes","notes":[{"clipId":1,"noteId":2}],"deltaTicks":-60}"#),
            Ok(Command::ResizeNotes {
                notes: vec![note(1, 2)],
                delta_ticks: -60,
            })
        );
        assert_eq!(
            edit(r#"{"type":"deleteNotes","notes":[{"clipId":5,"noteId":6}]}"#),
            Ok(Command::DeleteNotes { notes: vec![note(5, 6)] })
        );
        assert_eq!(
            edit(r#"{"type":"quantiseNotes","notes":[{"clipId":1,"noteId":2}],"stepTicks":240}"#),
            Ok(Command::QuantiseNotes {
                notes: vec![note(1, 2)],
                step_ticks: 240,
            })
        );
        assert_eq!(edit(r#"{"type":"setLength","bars":16}"#), Ok(Command::SetLength { bars: 16 }));
        assert_eq!(
            edit(r#"{"type":"setCycle","startTick":960,"endTick":7680}"#),
            Ok(Command::SetLoop {
                start_tick: 960,
                end_tick: 7680,
            })
        );
        assert_eq!(edit(r#"{"type":"setCycling","on":false}"#), Ok(Command::SetCycling { cycling: Cycling::Off }));
        assert_eq!(edit(r#"{"type":"setCycling","on":true}"#), Ok(Command::SetCycling { cycling: Cycling::On }));
        assert_eq!(edit(r#"{"type":"setTempo","bpm":92.5}"#), Ok(Command::SetTempo { bpm: 92.5 }));
        assert_eq!(
            edit(r#"{"type":"renameTrack","trackId":3,"name":"Lead"}"#),
            Ok(Command::RenameTrack {
                track: TrackId(3),
                name: "Lead".to_string(),
            })
        );
        assert_eq!(edit(r#"{"type":"removeTrack","trackId":4}"#), Ok(Command::RemoveTrack { track: TrackId(4) }));
        assert_eq!(edit(r#"{"type":"moveTrack","trackId":4,"place":0}"#), Ok(Command::MoveTrack { track: TrackId(4), place: 0 }));
        assert_eq!(edit(r#"{"type":"splitClip","clipId":3,"bar":9}"#), Ok(Command::SplitClip { clip: ClipId(3), bar: 9 }));
        assert_eq!(
            edit(r#"{"type":"renameClip","clipId":3,"name":"Fill"}"#),
            Ok(Command::RenameClip {
                clip: ClipId(3),
                name: "Fill".to_string(),
            })
        );
        assert_eq!(edit(r#"{"type":"deleteClip","clipId":3}"#), Ok(Command::DeleteClip { clip: ClipId(3) }));
        assert_eq!(
            edit(r#"{"type":"moveClip","clipId":3,"startTick":30720}"#),
            Ok(Command::MoveClip { clip: ClipId(3), start_tick: 30720, to_track: None })
        );
        assert_eq!(
            edit(r#"{"type":"moveClip","clipId":3,"startTick":30720,"toTrackId":2}"#),
            Ok(Command::MoveClip { clip: ClipId(3), start_tick: 30720, to_track: Some(TrackId(2)) })
        );
        assert_eq!(
            edit(r#"{"type":"duplicateClip","clipId":3,"startTick":15360}"#),
            Ok(Command::DuplicateClip { clip: ClipId(3), start_tick: 15360, to_track: None })
        );
        assert_eq!(
            edit(r#"{"type":"duplicateClip","clipId":3,"startTick":15360,"toTrackId":2}"#),
            Ok(Command::DuplicateClip { clip: ClipId(3), start_tick: 15360, to_track: Some(TrackId(2)) })
        );
        assert_eq!(
            edit(r#"{"type":"resizeClip","clipId":3,"startTick":3840,"endTick":7680}"#),
            Ok(Command::ResizeClip {
                clip: ClipId(3),
                start_tick: 3840,
                end_tick: 7680
            })
        );
        assert_eq!(
            edit(r#"{"type":"loopClip","clipId":3,"endTick":30720}"#),
            Ok(Command::LoopClip { clip: ClipId(3), end_tick: 30720 })
        );
        assert_eq!(
            edit(r#"{"type":"createClip","trackId":2,"startTick":30720,"endTick":46080,"name":""}"#),
            Ok(Command::CreateClip {
                track: TrackId(2),
                start_tick: 30720,
                end_tick: 46080,
                name: String::new(),
            })
        );
        assert_eq!(
            edit(r#"{"type":"fillGaps","trackId":2,"startTick":30720,"endTick":34560}"#),
            Ok(Command::FillGaps {
                track: TrackId(2),
                start_tick: 30720,
                end_tick: 34560,
            })
        );
        assert_eq!(edit(r#"{"type":"setKey","key":null}"#), Ok(Command::SetKey { key: None }));
    }

    #[test]
    fn each_note_of_a_velocity_edit_comes_with_the_velocity_it_is_to_have() {
        assert_eq!(
            edit(r#"{"type":"setVelocities","notes":[{"clipId":1,"noteId":2,"velocity":90},{"clipId":1,"noteId":3,"velocity":30}]}"#),
            Ok(Command::SetVelocities {
                notes: vec![(note(1, 2), 90), (note(1, 3), 30)],
            })
        );
    }

    #[test]
    fn the_page_sets_lyrics_and_pastes_a_sung_note_in_its_own_words() {
        let sung = |text| Lyric::new(text).unwrap();
        assert_eq!(
            edit(r#"{"type":"setLyrics","notes":[{"clipId":1,"noteId":2,"lyric":"twin"},{"clipId":1,"noteId":3,"lyric":""}]}"#),
            Ok(Command::SetLyrics { notes: vec![(note(1, 2), sung("twin")), (note(1, 3), Lyric::NONE)] })
        );
        assert_eq!(
            edit(r#"{"type":"addNote","trackId":2,"pitch":60,"startTick":480,"durationTicks":240,"velocity":100,"lyric":"star"}"#),
            Ok(Command::AddNote { track: TrackId(2), pitch: 60, start_tick: 480, duration_ticks: 240, velocity: 100, lyric: sung("star") })
        );
    }

    #[test]
    fn a_lyric_too_long_for_a_note_is_refused_in_the_cores_words() {
        let too_long = "a".repeat(32);
        let refused = edit(&format!(r#"{{"type":"setLyrics","notes":[{{"clipId":1,"noteId":2,"lyric":"{too_long}"}}]}}"#)).unwrap_err();

        assert_eq!(refused, "a lyric on one note is at most 31 bytes of text, and this is 32");
    }

    #[test]
    fn a_track_is_given_the_sound_whose_word_the_page_sends() {
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":1,"sound":"bass"}"#),
            Ok(Command::SetTrackSound {
                track: TrackId(1),
                sound: Sound::Bass,
            })
        );
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":2,"sound":"drums"}"#),
            Ok(Command::SetTrackSound {
                track: TrackId(2),
                sound: Sound::DrumKit,
            })
        );
    }

    #[test]
    fn a_track_is_given_the_plugin_the_page_picks_with_no_state_yet_or_has_its_plugin_cleared() {
        assert_eq!(
            edit(r#"{"type":"setTrackPlugin","trackId":1,"pluginId":"au:aumu:dls :appl"}"#),
            Ok(Command::SetTrackInstrument {
                track: TrackId(1),
                instrument: Some(saw_core::PluginRef { id: "au:aumu:dls :appl".to_string(), state: Vec::new() }),
            })
        );
        assert_eq!(edit(r#"{"type":"setTrackPlugin","trackId":1,"pluginId":null}"#), Ok(Command::SetTrackInstrument { track: TrackId(1), instrument: None }));
    }

    #[test]
    fn a_track_is_given_the_effect_the_page_picks_with_no_state_yet_or_loses_the_effect_in_the_place_the_page_names() {
        assert_eq!(
            edit(r#"{"type":"addTrackEffect","trackId":1,"pluginId":"au:aufx:lpas:appl"}"#),
            Ok(Command::AddTrackEffect { track: TrackId(1), effect: saw_core::PluginRef { id: "au:aufx:lpas:appl".to_string(), state: Vec::new() } })
        );
        assert_eq!(edit(r#"{"type":"removeTrackEffect","trackId":1,"place":2}"#), Ok(Command::RemoveTrackEffect { track: TrackId(1), place: 2 }));
    }

    #[test]
    fn a_track_tells_the_page_its_effects_in_order() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Piano", Sound::Synth);
        let mut session = Session::new(project);
        for id in ["au:aufx:lpas:appl", "au:aufx:dely:appl"] {
            session.edit(vec![Command::AddTrackEffect { track, effect: saw_core::PluginRef { id: id.to_string(), state: vec![1] } }]).expect("the effect is added");
        }
        let view = page_json(ProjectView::of(&session));
        let piano = view["tracks"].as_array().expect("tracks").iter().find(|t| t["id"] == track.0).expect("the piano").clone();
        assert_eq!(piano["effects"], serde_json::json!(["au:aufx:lpas:appl", "au:aufx:dely:appl"]));
    }

    #[test]
    fn picking_a_built_in_sound_on_a_plugin_track_clears_the_plugin_in_the_same_undo_step() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Piano", Sound::Synth);
        let mut session = Session::new(project);
        let picked = r#"[{"type":"setTrackPlugin","trackId":TRACK,"pluginId":"au:aumu:dls :appl"}]"#.replace("TRACK", &track.0.to_string());
        session.edit(commands_read(serde_json::from_str(&picked).expect("the page's words")).expect("an edit")).expect("the plugin is set");
        let cleared = r#"[{"type":"setTrackPlugin","trackId":TRACK,"pluginId":null},{"type":"setTrackSound","trackId":TRACK,"sound":"bass"}]"#.replace("TRACK", &track.0.to_string());
        session.edit(commands_read(serde_json::from_str(&cleared).expect("the page's words")).expect("an edit")).expect("the sound is set");
        let now = |session: &Session| track_of(session.project(), track).map(|t| (t.instrument.as_ref().map(|p| p.id.clone()), t.sound()));
        assert_eq!(now(&session), Some((None, Some(Sound::Bass))));

        session.undo().expect("one step back");

        assert_eq!(now(&session), Some((Some("au:aumu:dls :appl".to_string()), Some(Sound::Synth))));
    }

    #[test]
    fn a_tracks_glide_time_is_set_in_the_milliseconds_the_page_sends() {
        assert_eq!(
            edit(r#"{"type":"setGlideTime","trackId":2,"ms":120}"#),
            Ok(Command::SetGlideTime { track: TrackId(2), ms: 120 })
        );
    }

    #[test]
    fn an_edit_to_a_sound_there_is_no_word_for_is_refused_naming_the_word() {
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":1,"sound":"piano"}"#),
            Err("there is no sound called \"piano\"".to_string())
        );
    }

    #[test]
    fn a_key_from_the_page_is_a_root_from_0_for_c_to_11_for_b_and_a_scales_id() {
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":0,"scale":"major"}}"#),
            Ok(Command::SetKey {
                key: Some(Key::named(0, "major").unwrap()),
            })
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":11,"scale":"minor-pentatonic"}}"#),
            Ok(Command::SetKey {
                key: Some(Key::named(11, "minor-pentatonic").unwrap()),
            })
        );
    }

    #[test]
    fn an_edit_to_a_key_that_does_not_exist_is_refused_in_the_cores_words() {
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":0,"scale":"nope"}}"#),
            Err(Key::named(0, "nope").unwrap_err().to_string())
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":12,"scale":"major"}}"#),
            Err(Key::named(12, "major").unwrap_err().to_string())
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":12,"scale":"major"}}"#),
            Err("there is no note number 12: a key's root is 0 (C) to 11 (B)".to_string())
        );
    }

    #[test]
    fn a_note_reference_is_read_and_written_in_the_pages_words() {
        let read: NoteRefDto = serde_json::from_str(r#"{"clipId":7,"noteId":9}"#).unwrap();
        assert_eq!(NoteRef::from(read), note(7, 9));
        assert_eq!(serde_json::to_string(&NoteRefDto::from(note(7, 9))).unwrap(), r#"{"clipId":7,"noteId":9}"#);
    }

    fn track_setting(json: &str) -> TrackSetting {
        serde_json::from_str::<TrackSettingDto>(json).expect("the page's words for a track setting").into()
    }

    #[test]
    fn the_pages_words_for_each_track_setting_are_the_ones_read_here() {
        assert_eq!(track_setting(r#"{"type":"muted","on":true}"#), TrackSetting::Muted(true));
        assert_eq!(track_setting(r#"{"type":"soloed","on":false}"#), TrackSetting::Soloed(false));
        assert_eq!(track_setting(r#"{"type":"volume","volume":0.5}"#), TrackSetting::Volume(0.5));
        assert_eq!(track_setting(r#"{"type":"shownOnOthers","on":true}"#), TrackSetting::ShownOnOthers(true));
        assert_eq!(track_setting(r#"{"type":"showsOthers","on":false}"#), TrackSetting::ShowsOthers(false));
        assert_eq!(track_setting(r#"{"type":"folded","on":true}"#), TrackSetting::Folded(true));
    }

    #[test]
    fn turning_the_cycle_off_loads_the_engine_with_the_cycle_off() {
        let mut session = demo_session();
        assert!(ProjectView::of(&session).cycle_on);

        session.edit(vec![edit(r#"{"type":"setCycling","on":false}"#).unwrap()]).unwrap();

        let rate = 48_000;
        assert_eq!(sequence_of(&session, &AudioPool::new(rate), rate), Sequence::from_project_cycling(&session.audible(), rate, &[], Cycling::Off));
        assert!(!ProjectView::of(&session).cycle_on);
    }

    #[test]
    fn the_pages_cycle_range_with_the_cycle_off_turns_it_on_and_loads_the_engine_cycling() {
        let mut session = demo_session();
        session.edit(vec![edit(r#"{"type":"setCycling","on":false}"#).unwrap()]).unwrap();

        session.edit(vec![edit(r#"{"type":"setCycle","startTick":0,"endTick":3840}"#).unwrap()]).unwrap();

        let rate = 48_000;
        assert!(ProjectView::of(&session).cycle_on);
        assert_eq!(sequence_of(&session, &AudioPool::new(rate), rate), Sequence::from_project_cycling(&session.audible(), rate, &[], Cycling::On));
    }

    #[test]
    fn the_pages_words_for_a_project_are_the_ones_written_here() {
        let project = page_json(ProjectView::of(&demo_session()));
        assert_eq!(
            keys_of(&project),
            [
                "clipsShown", "countInOn", "cycleOn", "cycleRange", "doneSteps", "gridTicks", "key", "keySnap", "kindsOfChange", "lengthBars", "lengthTicks", "masterVolume", "masterVolumeCurve", "metronomeOn", "notes", "othersShown", "pads", "proposal",
                "recordInput", "recordSnap", "redoStep", "repeats", "restVolume", "reverbMix", "reverbSize", "setAside", "soundMenus", "sounds", "tempoBpm", "ticksPerBar", "ticksPerBeat", "timeSignature", "toolbarHidden", "trackHeads", "trackId",
                "tracks", "unsaved",
            ]
        );
        assert_eq!(keys_of(&project["timeSignature"]), ["denominator", "numerator"]);
        assert_eq!(keys_of(&project["cycleRange"]), ["endTick", "startTick"]);
        assert_eq!(
            keys_of(&project["tracks"][0]),
            [
                "clips", "effects", "folded", "glideMs", "id", "muted", "name", "pan", "panCurve", "plugin", "pluginSound", "reverbSend", "reverbSendCurve", "shownOnOthers", "showsOthers", "soloed",
                "sound", "soundSettings", "volume", "volumeCurve",
            ]
        );
        assert!(project["tracks"][0]["plugin"].is_null());
        assert!(project["tracks"][0]["pluginSound"].is_null());
        assert_eq!(keys_of(&project["tracks"][0]["clips"][0]), ["audioReachTick", "endTick", "id", "kind", "lengthTicks", "loopEndTick", "name", "offsetTicks", "startTick", "waveform"]);
        assert_eq!(keys_of(&project["sounds"][0]), ["defaults", "highPitch", "id", "kit", "lowPitch", "name", "oneNoteAtATime"]);
        assert_eq!(keys_of(&project["pads"][0]), ["name", "pitch"]);
        assert_eq!(
            keys_of(&project["notes"][0]),
            ["clipId", "durationTicks", "lyric", "noteId", "pitch", "startTick", "trackId", "velocity"]
        );
        assert!(project["key"].is_null() && project["proposal"].is_null() && project["redoStep"].is_null());
    }

    #[test]
    fn the_pages_words_for_each_curve_edit_are_the_ones_read_here() {
        let curve = |of: &str, change: &str| edit(&format!(r#"{{"type":"editCurve","of":{of},"edit":{change}}}"#));
        let volume = r#"{"setting":"volume","trackId":2}"#;

        assert_eq!(
            curve(volume, r#"{"type":"add","tick":480,"value":0.5}"#),
            Ok(Command::EditCurve { of: Automated::Volume(TrackId(2)), edit: CurveEdit::Add { tick: 480, value: 0.5 } })
        );
        assert_eq!(
            curve(r#"{"setting":"pan","trackId":2}"#, r#"{"type":"move","fromTick":480,"fromWhich":"second","tick":960,"value":-40}"#),
            Ok(Command::EditCurve { of: Automated::Pan(TrackId(2)), edit: CurveEdit::Move { from_tick: 480, from_which: Which::Second, tick: 960, value: -40.0 } })
        );
        assert_eq!(
            curve(volume, r#"{"type":"moveOnto","fromTick":0,"fromWhich":"first","ontoTick":480,"ontoWhich":"second","value":0.25}"#),
            Ok(Command::EditCurve {
                of: Automated::Volume(TrackId(2)),
                edit: CurveEdit::MoveOnto { from_tick: 0, from_which: Which::First, onto_tick: 480, onto_which: Which::Second, value: 0.25 }
            })
        );
        assert_eq!(
            curve(r#"{"setting":"reverbSend","trackId":2}"#, r#"{"type":"delete","tick":960,"which":"first"}"#),
            Ok(Command::EditCurve { of: Automated::ReverbSend(TrackId(2)), edit: CurveEdit::Delete { tick: 960, which: Which::First } })
        );
        assert_eq!(
            curve(volume, r#"{"type":"moveSeveral","points":[{"tick":0,"which":"first"},{"tick":480,"which":"second"}],"byTicks":-240,"byValue":0.125}"#),
            Ok(Command::EditCurve {
                of: Automated::Volume(TrackId(2)),
                edit: CurveEdit::MoveSeveral { points: vec![(0, Which::First), (480, Which::Second)], by_ticks: -240, by_value: 0.125 }
            })
        );
        assert_eq!(
            curve(volume, r#"{"type":"deleteSeveral","points":[{"tick":960,"which":"first"}]}"#),
            Ok(Command::EditCurve { of: Automated::Volume(TrackId(2)), edit: CurveEdit::DeleteSeveral { points: vec![(960, Which::First)] } })
        );
        assert_eq!(
            curve(volume, r#"{"type":"write","points":[{"tick":960,"value":0.5},{"tick":1920,"value":0.25}]}"#),
            Ok(Command::EditCurve {
                of: Automated::Volume(TrackId(2)),
                edit: CurveEdit::Write { points: vec![AutomationPoint::straight(960, 0.5), AutomationPoint::straight(1920, 0.25)] }
            })
        );
        assert_eq!(
            curve(volume, r#"{"type":"bend","tick":960,"which":"second","bend":-0.5}"#),
            Ok(Command::EditCurve { of: Automated::Volume(TrackId(2)), edit: CurveEdit::Bend { tick: 960, which: Which::Second, bend: -0.5 } })
        );
        assert_eq!(
            curve(volume, r#"{"type":"write","points":[{"tick":0,"value":0.5,"bend":0.25}]}"#),
            Ok(Command::EditCurve { of: Automated::Volume(TrackId(2)), edit: CurveEdit::Write { points: vec![AutomationPoint { bend: 0.25, ..AutomationPoint::straight(0, 0.5) }] } })
        );
        assert_eq!(
            curve(r#"{"setting":"masterVolume"}"#, r#"{"type":"clear"}"#),
            Ok(Command::EditCurve { of: Automated::MasterVolume, edit: CurveEdit::Clear })
        );
    }

    #[test]
    fn the_page_cannot_ask_to_put_back_a_whole_curve() {
        let restore = r#"{"type":"editCurve","of":{"setting":"masterVolume"},"edit":{"type":"restore","points":[]}}"#;

        assert!(serde_json::from_str::<CommandDto>(restore).is_err());
    }

    #[test]
    fn each_curve_edit_from_the_page_is_one_undo_step() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id.0;
        let volume = format!(r#"{{"setting":"volume","trackId":{track}}}"#);
        let send = |change: &str| edit(&format!(r#"{{"type":"editCurve","of":{volume},"edit":{change}}}"#)).unwrap();

        session.edit(vec![send(r#"{"type":"add","tick":0,"value":0.25}"#)]).unwrap();
        session.edit(vec![send(r#"{"type":"move","fromTick":0,"fromWhich":"first","tick":960,"value":0.75}"#)]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["tracks"][0]["volumeCurve"], serde_json::json!([{ "tick": 960, "value": 0.75 }]));
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(2));
        session.undo().unwrap();
        assert_eq!(page_json(ProjectView::of(&session))["tracks"][0]["volumeCurve"], serde_json::json!([{ "tick": 0, "value": 0.25 }]));
    }

    #[test]
    fn a_curve_reaches_the_page_as_its_points_in_the_settings_own_units() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id;
        let add = |of, tick, value| Command::EditCurve { of, edit: CurveEdit::Add { tick, value } };
        session
            .edit(vec![add(Automated::Pan(track), 0, -100.0), add(Automated::Pan(track), 3_840, 50.0), add(Automated::MasterVolume, 960, 20.0)])
            .expect("the points are added");

        let project = page_json(ProjectView::of(&session));

        assert_eq!(project["tracks"][0]["panCurve"], serde_json::json!([{ "tick": 0, "value": -100.0 }, { "tick": 3_840, "value": 50.0 }]));
        assert_eq!(project["masterVolumeCurve"], serde_json::json!([{ "tick": 960, "value": 20.0 }]));
        assert_eq!(project["tracks"][0]["volumeCurve"], serde_json::json!([]));
        assert_eq!(project["tracks"][0]["reverbSendCurve"], serde_json::json!([]));
    }

    #[test]
    fn a_bent_ramp_reaches_the_page_with_its_bend_and_a_straight_one_without() {
        let mut session = demo_session();
        let of = Automated::MasterVolume;
        let add = |tick, value| Command::EditCurve { of, edit: CurveEdit::Add { tick, value } };
        session.edit(vec![add(0, 0.0), add(960, 50.0), add(1_920, 10.0)]).unwrap();
        session.edit(vec![Command::EditCurve { of, edit: CurveEdit::Bend { tick: 960, which: Which::First, bend: 0.5 } }]).unwrap();

        let project = page_json(ProjectView::of(&session));

        assert_eq!(
            project["masterVolumeCurve"],
            serde_json::json!([{ "tick": 0, "value": 0.0 }, { "tick": 960, "value": 50.0, "bend": 0.5 }, { "tick": 1_920, "value": 10.0 }])
        );
    }

    #[test]
    fn a_track_playing_a_plugin_tells_the_page_its_id() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id;
        let plugin = saw_core::PluginRef { id: "au:aumu:dls :appl".to_string(), state: vec![1] };
        session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin) }]).expect("the plugin is set");
        assert_eq!(page_json(ProjectView::of(&session))["tracks"][0]["plugin"], "au:aumu:dls :appl");
    }

    #[test]
    fn a_track_playing_a_plugin_tells_the_page_the_sound_it_is_on() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id;
        let state = b"<Preset InstrumentPath=\"Instruments/Bank/Pad/80's Sci-Fi Movie.st3i\"/>".to_vec();
        let plugin = saw_core::PluginRef { id: "au:aumu:Syn2:IKML".to_string(), state };
        session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin) }]).expect("the plugin is set");
        assert_eq!(page_json(ProjectView::of(&session))["tracks"][0]["pluginSound"], "80's Sci-Fi Movie");
    }

    #[test]
    fn each_track_of_the_demo_carries_its_one_clip_named_after_it_from_the_start_to_the_end() {
        let session = demo_session();
        let project = session.project();
        let view = page_json(ProjectView::of(&session));

        for (track, seen) in project.tracks().iter().zip(view["tracks"].as_array().expect("the tracks")) {
            let clip = track.placements[0].clip;
            assert_eq!(
                seen["clips"],
                serde_json::json!([{
                    "id": clip.0,
                    "name": track.name,
                    "startTick": 0,
                    "lengthTicks": project.length_ticks(),
                    "endTick": project.length_ticks(),
                    "loopEndTick": project.length_ticks(),
                    "offsetTicks": 0,
                    "kind": "midi",
                    "waveform": null,
                    "audioReachTick": null
                }]),
                "{}",
                track.name
            );
        }
        assert_eq!(view["tracks"].as_array().map(Vec::len), Some(project.tracks().len()));
    }

    #[test]
    fn an_audio_clip_reaches_the_page_as_audio_with_no_file_name() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let source = saw_core::AudioSource { file: "audio/take.wav".to_string(), start_frame: 0, frames: 96_000, rate: 48_000, trimmed_frames: 0 };
        let take = project.add_clip(Clip::audio(bar, source).named("take 2"));
        project.place_clip(vocals, take, 0);

        let clips = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"].clone();

        assert_eq!(clips[0]["kind"], "audio");
        assert_eq!(clips[0]["waveform"]["fileKey"], waveforms::file_key("audio/take.wav"));
        assert!(!clips.to_string().contains("take.wav"));
    }

    #[test]
    fn an_audio_clip_whose_file_is_missing_still_tells_the_page_the_bar_its_file_ends_in() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(saw_core::Command::SetLength { bars: 16 }).unwrap();
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let frames_a_bar_at_120_bpm = 2 * 48_000;
        let two_and_a_half_bars = 5 * frames_a_bar_at_120_bpm / 2;
        let source = saw_core::AudioSource { file: "audio/take.wav".to_string(), start_frame: 0, frames: two_and_a_half_bars, rate: 48_000, trimmed_frames: 0 };
        let take = project.add_clip(Clip::audio(bar, source).named("take 2"));
        project.place_clip(vocals, take, 4 * bar);
        let session = Session::new(project).with_audio_missing(MissingAudio::of(["audio/take.wav".to_string()]));

        let clip = page_json(ProjectView::of(&session))["tracks"][0]["clips"][0].clone();

        assert_eq!((clip["kind"].clone(), clip["waveform"].clone()), (serde_json::json!("missingAudio"), serde_json::Value::Null));
        assert_eq!(clip["audioReachTick"], serde_json::json!(7 * bar));
    }

    #[test]
    fn an_audio_clip_trimmed_at_its_start_reaches_the_page_with_how_far_into_its_audio_it_starts() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let source = saw_core::AudioSource { file: "audio/take.wav".to_string(), start_frame: 0, frames: 4 * 96_000, rate: 48_000, trimmed_frames: 0 };
        let take = project.add_clip(Clip::audio(4 * bar, source).named("take 2"));
        project.place_clip(vocals, take, bar);
        let mut session = Session::new(project);
        session.edit(vec![saw_core::Command::ResizeClip { clip: take, start_tick: 3 * bar, end_tick: 5 * bar }]).expect("the trim");

        let clips = page_json(ProjectView::of(&session))["tracks"][0]["clips"].clone();

        assert_eq!((clips[0]["startTick"].clone(), clips[0]["offsetTicks"].clone()), (serde_json::json!(3 * bar), serde_json::json!(2 * bar)));
    }

    #[test]
    fn an_audio_clip_trimmed_by_two_bars_at_120_bpm_tells_the_page_its_audio_starts_one_bar_before_it_at_60() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let source = saw_core::AudioSource { file: "audio/take.wav".to_string(), start_frame: 0, frames: 4 * 96_000, rate: 48_000, trimmed_frames: 0 };
        let take = project.add_clip(Clip::audio(4 * bar, source).named("take 2"));
        project.place_clip(vocals, take, bar);
        let mut session = Session::new(project);
        session.edit(vec![saw_core::Command::ResizeClip { clip: take, start_tick: 3 * bar, end_tick: 5 * bar }]).expect("the trim");
        session.edit(vec![saw_core::Command::SetTempo { bpm: 60.0 }]).expect("the tempo");

        let clips = page_json(ProjectView::of(&session))["tracks"][0]["clips"].clone();

        assert_eq!((clips[0]["startTick"].clone(), clips[0]["offsetTicks"].clone()), (serde_json::json!(3 * bar), serde_json::json!(bar)));
    }

    #[test]
    fn a_tracks_clips_reach_the_page_in_the_order_they_play_each_with_its_name_and_ending_by_the_projects_end() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track("Synth");
        let bar = project.time_signature().ticks_per_bar();
        let past_the_end = project.add_clip(Clip::midi(bar, Vec::new()).named("Outro"));
        let running_past_the_end = project.add_clip(Clip::midi(2 * bar, Vec::new()).named("Verse"));
        let first = project.add_clip(Clip::midi(2 * bar, Vec::new()).named("Verse"));
        project.place_clip(track, past_the_end, 5 * bar);
        project.place_clip(track, running_past_the_end, 3 * bar);
        project.place_clip(track, first, 0);

        let clips = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"].clone();

        assert_eq!(
            clips,
            serde_json::json!([
                { "id": first.0, "name": "Verse", "startTick": 0, "lengthTicks": 2 * bar, "endTick": 2 * bar, "loopEndTick": 2 * bar, "offsetTicks": 0, "kind": "midi", "waveform": null, "audioReachTick": null },
                { "id": running_past_the_end.0, "name": "Verse", "startTick": 3 * bar, "lengthTicks": 2 * bar, "endTick": 4 * bar, "loopEndTick": 4 * bar, "offsetTicks": 0, "kind": "midi", "waveform": null, "audioReachTick": null },
                { "id": past_the_end.0, "name": "Outro", "startTick": 5 * bar, "lengthTicks": bar, "endTick": 5 * bar, "loopEndTick": 5 * bar, "offsetTicks": 0, "kind": "midi", "waveform": null, "audioReachTick": null },
            ])
        );
    }

    #[test]
    fn a_loops_repeats_reach_the_page_as_their_own_list_with_no_note_id_while_its_notes_are_played_once() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track("Synth");
        let bar = project.time_signature().ticks_per_bar();
        let riff = project.add_clip(Clip::midi(bar, vec![Note::new(60, 0, bar / 4, 100)]).named("Riff"));
        project.place(track, ClipPlacement::at(riff, bar).looping_over(3 * bar));

        let view = page_json(ProjectView::of(&Session::new(project)));

        assert_eq!(view["notes"].as_array().map(Vec::len), Some(1));
        assert_eq!(view["notes"][0]["startTick"], bar);
        let source = &view["notes"][0];
        let repeat_at = |start_tick: u64| {
            serde_json::json!({
                "clipId": riff.0,
                "trackId": track.0,
                "pitch": source["pitch"],
                "startTick": start_tick,
                "durationTicks": source["durationTicks"],
                "velocity": source["velocity"],
            })
        };
        assert_eq!(view["repeats"], serde_json::json!([repeat_at(2 * bar), repeat_at(3 * bar)]));
        assert_eq!(view["tracks"][0]["clips"][0]["endTick"], bar * 2);
        assert_eq!(view["tracks"][0]["clips"][0]["loopEndTick"], bar * 4, "the loop's end, cut at the project's end");
    }

    #[test]
    fn a_project_with_no_loops_sends_the_page_no_repeats() {
        assert_eq!(page_json(ProjectView::of(&demo_session()))["repeats"], serde_json::json!([]));
    }

    #[test]
    fn the_page_is_given_each_sound_pad_and_note_with_its_own_values() {
        let mut project = page_json(ProjectView::of(&demo_session()));
        for sound in project["sounds"].as_array_mut().unwrap() {
            sound.as_object_mut().unwrap().remove("defaults");
        }
        assert_eq!(
            project["sounds"][0],
            serde_json::json!({ "id": "synth", "name": "Synth", "kit": false, "oneNoteAtATime": false, "lowPitch": 48, "highPitch": 71 })
        );
        assert_eq!(
            project["sounds"][1],
            serde_json::json!({ "id": "bass", "name": "Bass", "kit": false, "oneNoteAtATime": true, "lowPitch": 28, "highPitch": 51 })
        );
        assert_eq!(
            project["sounds"][2],
            serde_json::json!({ "id": "sub-bass", "name": "Sub bass", "kit": false, "oneNoteAtATime": true, "lowPitch": 28, "highPitch": 51 })
        );
        assert_eq!(
            project["sounds"][15],
            serde_json::json!({ "id": "drums", "name": "Drums", "kit": true, "oneNoteAtATime": false, "lowPitch": 36, "highPitch": 50 })
        );
        assert_eq!(project["sounds"].as_array().map(Vec::len), Some(SOUNDS.len()));
        assert_eq!(project["pads"][0], serde_json::json!({ "pitch": 36, "name": "kick" }));
        assert_eq!(project["pads"].as_array().map(Vec::len), Some(PADS.len()));
        let kinds: Vec<serde_json::Value> = KINDS_OF_CHANGE.iter().map(|kind| serde_json::json!({ "kind": kind.name, "wording": kind.wording })).collect();
        assert_eq!(project["kindsOfChange"], serde_json::Value::from(kinds));
        assert_eq!(
            project["notes"][0],
            serde_json::json!({ "clipId": 1, "noteId": 1, "trackId": 2, "pitch": 45, "startTick": 0, "durationTicks": 3600, "velocity": 90, "lyric": "" })
        );
        assert_eq!(project["timeSignature"], serde_json::json!({ "numerator": 4, "denominator": 4 }));
        assert_eq!(project["cycleRange"], serde_json::json!({ "startTick": 0, "endTick": 7680 }));
    }

    #[test]
    fn the_page_is_given_a_proposals_variations_parts_and_added_notes_with_their_own_values() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let proposal = page_json(ProjectView::of(&session))["proposal"].clone();
        assert_eq!((proposal["id"].clone(), proposal["pickedForAll"].clone()), (serde_json::json!(1), serde_json::json!(0)));
        assert_eq!(proposal["variations"], serde_json::json!([{ "label": "" }]));
        assert_eq!(
            proposal["tracks"],
            serde_json::json!([
                { "trackId": 2, "picked": 0, "name": "Synth", "notes": 11, "kinds": [{ "kind": "new", "notes": 2 }, { "kind": "removed", "notes": 9 }], "summary": "" },
            ])
        );
        let part = &proposal["parts"][0];
        assert_eq!(part["trackId"], 2);
        assert_eq!(part["range"], serde_json::json!({ "startTick": 0, "endTick": 3840 }));
        assert_eq!(part["removed"][0], serde_json::json!({ "clipId": 1, "noteId": 1 }));
        assert_eq!(part["removed"].as_array().map(Vec::len), Some(9));
        assert_eq!(
            part["added"],
            serde_json::json!([
                { "pitch": 60, "startTick": 0, "durationTicks": 960, "velocity": 100, "lyric": "" },
                { "pitch": 64, "startTick": 960, "durationTicks": 960, "velocity": 90, "lyric": "" },
            ])
        );
    }

    #[test]
    fn a_proposed_note_carries_the_lyric_claude_would_set_on_it() {
        let mut session = demo_session();
        session.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C4 1/4 v100 \"star\"\n1.2.000 E4 1/4 v90")).unwrap();

        let added = page_json(ProjectView::of(&session))["proposal"]["parts"][0]["added"].clone();

        assert_eq!((added[0]["lyric"].clone(), added[1]["lyric"].clone()), (serde_json::json!("star"), serde_json::json!("")));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn the_page_is_told_why_the_open_proposal_could_not_be_applied() {
        let mut session = demo_session();
        let id = rewrite_bar_1(&mut session);
        let not_applied = |session: &Session| page_json(ProjectView::of(session))["proposal"]["notApplied"].clone();
        assert!(not_applied(&session).is_null());

        session.refuse_accept(id, "a hand check");

        assert_eq!(not_applied(&session), "a hand check");
    }

    #[test]
    fn the_pages_words_for_a_key_carry_its_notes_so_the_page_needs_no_table_of_scales() {
        let key = page_json(KeyView::from(Key::named(9, "minor").unwrap()));
        assert_eq!(key, serde_json::json!({ "root": 9, "scale": "minor", "pitchClasses": [0, 2, 4, 5, 7, 9, 11] }));
        assert_eq!(page_json(scales())[0], serde_json::json!({ "id": SCALES[0].id, "name": SCALES[0].name }));
    }

    #[test]
    fn the_pages_words_for_a_proposal_are_the_ones_written_here() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let project = page_json(ProjectView::of(&session));
        let proposal = &project["proposal"];
        assert_eq!(keys_of(proposal), ["hearing", "id", "notApplied", "parts", "pickedForAll", "tracks", "variations"]);
        assert_eq!(proposal["hearing"], "proposal");
        assert_eq!(keys_of(&proposal["variations"][0]), ["label"]);
        assert_eq!(keys_of(&proposal["tracks"][0]), ["kinds", "name", "notes", "picked", "summary", "trackId"]);
        assert_eq!(keys_of(&proposal["tracks"][0]["kinds"][0]), ["kind", "notes"]);
        assert_eq!(keys_of(&proposal["parts"][0]), ["added", "range", "removed", "trackId"]);
        assert_eq!(keys_of(&proposal["parts"][0]["added"][0]), ["durationTicks", "lyric", "pitch", "startTick", "velocity"]);
        assert_eq!(keys_of(&proposal["parts"][0]["removed"][0]), ["clipId", "noteId"]);
        assert_eq!(serde_json::from_str::<HearingDto>(r#""original""#).map(Hearing::from).ok(), Some(Hearing::Original));
    }

    #[test]
    fn a_track_row_is_written_for_the_page_with_its_keys_in_this_order() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let rows = rows_of(session.proposal().unwrap());
        assert_eq!(
            serde_json::to_string(&rows).unwrap(),
            r#"[{"trackId":2,"picked":0,"name":"Synth","notes":11,"kinds":[{"kind":"new","notes":2},{"kind":"removed","notes":9}],"summary":""}]"#
        );
    }

    #[test]
    fn each_track_row_gives_the_page_the_summary_its_write_gave() {
        let mut session = demo_session();
        let said = "A busier line that climbs to the top of bar 1.";
        session.write_notes(NotesWrite { summary: said, ..NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE) }).unwrap();

        let proposal = page_json(ProjectView::of(&session))["proposal"].clone();

        assert_eq!(proposal["tracks"][0]["summary"], said);
    }

    #[test]
    fn a_set_aside_proposal_is_shown_with_why_and_a_row_per_track_by_its_name_when_proposed() {
        let mut session = demo_session();
        let first_track = session.project().tracks()[0].name.clone();
        session.write_notes(NotesWrite::new(&first_track, 1, 1, DEMO_BAR_1_REWRITE)).unwrap();
        session.reject();

        let view = page_json(ProjectView::of(&session));

        let kept = &view["setAside"][0];
        assert_eq!(kept["why"], "rejected");
        assert_eq!(kept["pickedForAll"], 0);
        assert_eq!(kept["tracks"][0]["name"], first_track.as_str());
        assert_eq!(kept["tracks"][0]["notes"], 11);
        assert_eq!(kept["tracks"][0]["kinds"][0], serde_json::json!({ "kind": "new", "notes": 2 }));
        assert_eq!(kept["cantBringBack"], serde_json::Value::Null);
    }

    #[test]
    fn each_track_row_shows_the_variation_picked_for_it_and_that_variation_s_part() {
        let mut session = demo_session();
        session.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) }]).unwrap();
        let bass = session.project().tracks()[1].id;
        let busy = NotesWrite { variation: Some("Busy"), ..NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE) };
        let id = session.write_notes(busy).unwrap().id;
        let busy_bass = NotesWrite { variation: Some("Busy"), into: Some(id), ..NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100") };
        session.write_notes(busy_bass).unwrap();
        let sparse = NotesWrite { variation: Some("Sparse"), into: Some(id), ..NotesWrite::new("Synth", 1, 1, "") };
        session.write_notes(sparse).unwrap();

        session.pick_variation(id, Some(bass), 1);
        let proposal = page_json(ProjectView::of(&session))["proposal"].clone();

        assert_eq!(proposal["pickedForAll"], serde_json::Value::Null);
        assert_eq!(
            proposal["tracks"],
            serde_json::json!([
                { "trackId": 2, "picked": 0, "name": "Synth", "notes": 11, "kinds": [{ "kind": "new", "notes": 2 }, { "kind": "removed", "notes": 9 }], "summary": "" },
                { "trackId": bass.0, "picked": 1, "name": "Bass", "notes": 0, "kinds": [], "summary": "" },
            ])
        );
        assert_eq!(proposal["parts"].as_array().map(Vec::len), Some(1), "Sparse leaves the bass as it is");
        session.reject();
        let kept = page_json(ProjectView::of(&session))["setAside"][0].clone();
        assert_eq!((kept["pickedForAll"].clone(), kept["tracks"][1]["picked"].clone()), (serde_json::Value::Null, serde_json::json!(1)));
    }

    #[test]
    fn a_set_aside_proposal_that_cannot_come_back_is_shown_with_the_cards_words_for_why() {
        let mut session = demo_session();
        let first_track = session.project().tracks()[0].name.clone();
        session.write_notes(NotesWrite::new(&first_track, 2, 2, "2.1.000 C4 1/4 v100")).unwrap();
        session.reject();
        session.edit(vec![Command::SetLength { bars: 1 }]).unwrap();

        let view = page_json(ProjectView::of(&session));

        assert_eq!(view["setAside"][0]["cantBringBack"], "Can't bring back: bar 2 is past the end of the project (1 bar)");
    }

    #[test]
    fn a_set_aside_transform_whose_notes_were_all_deleted_is_shown_as_able_to_come_back() {
        let mut session = demo_session();
        let first_track = session.project().tracks()[0].clone();
        let bar_1 = TransformTarget::Bars { track: &first_track.name, start_bar: 1, end_bar: 1, pitches: "" };
        session.transform_notes(bar_1, Transform::Transpose { semitones: 2 }).unwrap();
        session.reject();
        let bar_length = session.project().time_signature().ticks_per_bar();
        let notes: Vec<NoteRef> = session.project().timeline_notes().into_iter().filter(|n| n.track == first_track.id && n.start_tick < bar_length).map(|n| n.id).collect();
        assert!(!notes.is_empty(), "the transform changed notes in bar 1");
        session.edit(vec![Command::DeleteNotes { notes }]).unwrap();

        let view = page_json(ProjectView::of(&session));

        assert_eq!(view["setAside"][0]["cantBringBack"], serde_json::Value::Null);
    }

    #[test]
    fn every_why_is_named_for_the_page() {
        let named = [
            (WhySetAside::Rejected, "rejected"),
            (WhySetAside::HandEdit, "handEdit"),
            (WhySetAside::Undo, "undo"),
            (WhySetAside::Redo, "redo"),
            (WhySetAside::Replaced, "replaced"),
            (WhySetAside::TrackChange, "trackChange"),
            (WhySetAside::ClipChange, "clipChange"),
            (WhySetAside::CutOff, "cutOff"),
            (WhySetAside::Saved, "saved"),
        ];
        for (why, word) in named {
            assert_eq!(page_json(WhySetAsideDto::from(why)), word);
        }
    }

    #[test]
    fn the_pages_words_for_each_answer_are_the_ones_written_here() {
        assert_eq!(keys_of(&page_json(edit_result())), ["notes", "project"]);
        assert_eq!(
            keys_of(&page_json(StepUndoResult {
                edit: edit_result(),
                undone: true,
            })),
            ["notes", "project", "undone"]
        );
    }

    #[test]
    fn a_new_project_is_in_the_meter_the_page_asks_for() {
        let seven_eight: TimeSignatureDto = serde_json::from_str(r#"{"numerator":7,"denominator":8}"#).unwrap();
        assert_eq!(seven_eight.asked(), Ok(TimeSignature::new(7, 8)));
        let bad = TimeSignatureDto { numerator: 4, denominator: 3 };
        assert_eq!(bad.asked(), Err(TimeSignature::try_new(4, 3).unwrap_err().to_string()));
    }

    #[test]
    fn each_menu_id_is_a_file_item_a_switch_or_not_ours() {
        assert_eq!(menu_choice("quit"), MenuChoice::NotOurs);
        for id in files::file_item_ids() {
            assert_eq!(menu_choice(id), MenuChoice::FileItem(id));
        }
        assert_eq!(menu_choice("settings"), MenuChoice::Settings);
        assert_eq!(menu_choice("customizeToolbar"), MenuChoice::CustomizeToolbar);
        assert_eq!(menu_choice("trackHeadPan"), MenuChoice::TrackHead(track_heads::Part::Pan));
        assert_eq!(menu_choice("layoutApply:Mix"), MenuChoice::Layout(layouts::LayoutChoice::Apply("Mix")));
        assert_eq!(menu_choice("layoutSaveAs"), MenuChoice::Layout(layouts::LayoutChoice::SaveAs));
        assert_eq!(menu_choice("trackDuplicate"), MenuChoice::Track(track_menu::TrackChoice::Duplicate));
        assert_eq!(menu_choice("trackNew:audio"), MenuChoice::Track(track_menu::TrackChoice::NewTrack { sound: "audio" }));
        assert_eq!(menu_choice("askBeforeDiscardingAProposal"), MenuChoice::NotOurs, "left the Edit menu for Settings");
        assert_eq!(menu_choice("undoClaudesMixChanges"), MenuChoice::NotOurs, "left the Edit menu for Settings");
        assert_eq!(menu_choice("connectAnAiApp"), MenuChoice::NotOurs, "left the Edit menu for Settings");
        assert_eq!(menu_choice("letAiAppsConnect"), MenuChoice::NotOurs);
        assert_eq!(menu_choice("about"), MenuChoice::NotOurs);
        assert_eq!(menu_choice(""), MenuChoice::NotOurs);
    }

    #[test]
    fn a_new_or_opened_project_keeps_the_switch_for_claudes_mix_changes() {
        let mut old = demo_session();
        old.set_mix_changes_undoable(true);

        assert!(with_the_switch_of(&old, demo_session()).mix_changes_are_undo_steps());
        assert!(!with_the_switch_of(&demo_session(), demo_session()).mix_changes_are_undo_steps());
    }

    #[test]
    fn an_edit_answers_with_the_project_and_the_notes_it_touched() {
        let session = demo_session();
        let answer = EditResult::after(&session, Ok(vec![note(1, 2), note(1, 3)])).unwrap();
        assert_eq!(page_json(answer.notes), serde_json::json!([{ "clipId": 1, "noteId": 2 }, { "clipId": 1, "noteId": 3 }]));
    }

    #[test]
    fn a_refused_edit_answers_with_the_cores_refusal() {
        let mut session = demo_session();
        let refusal = session.edit(vec![Command::RemoveTrack { track: TrackId(99) }]).unwrap_err();
        assert_eq!(EditResult::after(&session, Err(refusal.clone())).map(|_| ()), Err(refusal.to_string()));
    }

    fn hand_step_read(project: &Project, json: &str) -> Result<HandStep, String> {
        hand_step(project, &importing::AudioPicks::default(), serde_json::from_str::<HandStepDto>(json).expect("the page's words for a hand step"))
    }

    #[test]
    fn the_pages_words_for_each_hand_step_are_the_ones_read_here() {
        let session = demo_session();
        let project = session.project();
        let synth = project.tracks()[0].id;
        let tempo = Command::SetTempo { bpm: 96.0 };
        let tempo_json = r#"{"type":"setTempo","bpm":96}"#;

        assert_eq!(hand_step_read(project, &format!(r#"{{"type":"command","command":{tempo_json}}}"#)), Ok(HandStep::Edit(vec![tempo.clone()])));
        assert_eq!(
            hand_step_read(project, &format!(r#"{{"type":"commands","commands":[{tempo_json},{tempo_json}]}}"#)),
            Ok(HandStep::Edit(vec![tempo.clone(), tempo]))
        );
        assert_eq!(hand_step_read(project, r#"{"type":"undo"}"#), Ok(HandStep::Undo));
        assert_eq!(hand_step_read(project, r#"{"type":"redo"}"#), Ok(HandStep::Redo));
        assert_eq!(hand_step_read(project, r#"{"type":"undoStep","step":7}"#), Ok(HandStep::UndoStep(7)));
        assert_eq!(
            hand_step_read(project, r#"{"type":"addTrack","sound":"bass"}"#),
            Ok(HandStep::Edit(vec![track_added(project, TrackKind::Instrument(Sound::Bass))]))
        );
        assert_eq!(
            hand_step_read(project, &format!(r#"{{"type":"duplicateTrack","trackId":{}}}"#, synth.0)),
            Ok(HandStep::Edit(vec![track_duplicated(project, synth)]))
        );
    }

    #[test]
    fn an_import_step_for_a_pick_not_waiting_is_refused_with_the_importers_words() {
        let session = demo_session();

        assert_eq!(
            hand_step_read(session.project(), r#"{"type":"importAudio","pick":3,"trackId":null,"bar":1}"#),
            Err("No audio file is waiting to be imported: choose File > Import Audio… again.".to_string())
        );
    }

    #[test]
    fn an_audio_track_added_by_hand_is_numbered_by_its_place_and_the_page_is_told_its_sound_is_audio() {
        let mut session = demo_session();

        let step = hand_step_read(session.project(), r#"{"type":"addTrack","sound":"audio"}"#);
        assert_eq!(step, Ok(HandStep::Edit(vec![Command::AddTrack { name: "Track 2".to_string(), kind: TrackKind::Audio }])));
        session.edit(vec![track_added(session.project(), TrackKind::Audio)]).unwrap();

        let project = page_json(ProjectView::of(&session));
        let audio = &project["tracks"][1];
        assert_eq!((&audio["name"], &audio["sound"]), (&serde_json::json!("Track 2"), &serde_json::json!("audio")));
        assert_eq!(audio["clips"], serde_json::json!([]));
    }

    #[test]
    fn a_track_added_by_hand_is_numbered_by_its_place_and_not_named_after_its_sound() {
        let mut session = Session::new(launch_project());

        session.edit(vec![track_added(session.project(), TrackKind::Instrument(Sound::DrumKit))]).unwrap();

        let names: Vec<&str> = session.project().tracks().iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Track 1", "Track 2"]);
    }

    #[test]
    fn a_hand_step_to_a_sound_there_is_no_word_for_is_refused_naming_the_word() {
        let session = demo_session();

        assert_eq!(
            hand_step_read(session.project(), r#"{"type":"addTrack","sound":"kazoo"}"#),
            Err("there is no sound called \"kazoo\"".to_string())
        );
    }

    #[test]
    fn a_hand_step_is_asked_about_as_the_step_the_edit_would_take() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let synth = session.project().tracks()[0].id;
        let asked = |session: &Session, json: &str| session.would_set_aside(&hand_step_read(session.project(), json).unwrap());

        assert!(asked(&session, r#"{"type":"addTrack","sound":"bass"}"#));
        assert!(!asked(&session, &format!(r#"{{"type":"duplicateTrack","trackId":{}}}"#, synth.0)));
        assert!(!asked(&session, r#"{"type":"command","command":{"type":"setTempo","bpm":96}}"#));
    }

    #[test]
    fn a_copy_of_a_track_is_named_after_the_original() {
        let session = demo_session();
        let synth = session.project().tracks()[0].id;
        assert_eq!(copy_name(session.project(), synth), session.project().next_copy_name("Synth"));
        assert_eq!(copy_name(session.project(), synth), "Synth copy");
    }

    #[test]
    fn a_track_that_is_not_there_is_copied_with_no_name_so_the_core_says_it_is_not_there() {
        let mut session = demo_session();
        let name = copy_name(session.project(), TrackId(99));
        assert_eq!(name, "");
        assert!(session.edit(vec![Command::DuplicateTrack { track: TrackId(99), name }]).is_err());
    }

    #[test]
    fn a_pad_is_played_by_the_pitch_its_hits_are_written_as() {
        let pad = PADS[0];
        assert_eq!(pad_written_as(pad.pitch()).map(|p| p.pitch()), Ok(pad.pitch()));
        let no_pad = (0..=127).find(|pitch| PADS.iter().all(|pad| pad.pitch() != *pitch)).unwrap();
        assert_eq!(
            pad_written_as(no_pad).map(|p| p.pitch()),
            Err(format!("no pad of the drum kit is written as pitch {no_pad}"))
        );
    }

    #[test]
    fn the_stored_api_key_is_the_text_the_keychain_holds() {
        assert_eq!(api_key_read(Ok(b"sk-ant-1".to_vec())), Ok(Some("sk-ant-1".to_string())));
        assert_eq!(api_key_read(Ok(vec![0xff, 0xfe])), Err("the stored API key is not text".to_string()));
    }

    #[test]
    fn no_api_key_saved_yet_is_not_an_error() {
        assert_eq!(KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND, -25300);
        assert_eq!(api_key_read(Err(security_framework::base::Error::from_code(KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND))), Ok(None));
    }

    #[test]
    fn a_keychain_that_cannot_be_read_says_why() {
        let denied = security_framework::base::Error::from_code(-25293);
        assert_eq!(api_key_read(Err(denied)), Err(format!("could not read the API key from the Keychain: {denied}")));
    }

    #[test]
    fn an_api_key_is_saved_trimmed_and_never_empty() {
        assert_eq!(api_key_to_save("  sk-ant-1\n"), Ok("sk-ant-1"));
        assert_eq!(api_key_to_save(" \t\n"), Err("the API key is empty".to_string()));
        assert_eq!((KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT), ("com.saw.app", "anthropic-api-key"));
    }

    #[test]
    fn the_output_device_is_named_in_the_log_with_what_it_gave() {
        let info = OutputInfo {
            device_name: "MacBook Pro Speakers".to_string(),
            sample_rate: 48_000,
            channels: 2,
            buffer_size: "512".to_string(),
        };
        assert_eq!(output_words(&info), "audio output: MacBook Pro Speakers @ 48000 Hz, 2 ch, buffer 512");
    }

    #[test]
    fn a_press_of_play_the_stalled_audio_thread_may_never_hear_is_answered_with_why() {
        assert_eq!(what_the_toggle_answers(Sent::Queued), Ok(()));
        assert_eq!(
            what_the_toggle_answers(Sent::Stalled),
            Err("the audio thread has not run for a second or more, so the sound output may have stopped".to_string())
        );
    }

    #[test]
    fn the_app_starts_on_an_empty_project_in_common_time_until_the_last_is_reopened() {
        assert_eq!(launch_project(), Project::empty(TimeSignature::new(4, 4)));
    }

    #[test]
    fn a_refused_edit_still_closes_the_open_proposal_so_what_sounds_can_change() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let refused = session.edit(vec![Command::RemoveTrack { track: TrackId(99) }]);
        assert!(refused.is_err());
        assert!(session.proposal().is_none());
    }

    #[test]
    fn a_poisoned_lock_is_an_error_for_the_page_naming_the_lock() {
        let folder = Arc::new(Mutex::new(None::<PathBuf>));
        let poisoner = Arc::clone(&folder);
        let _ = std::thread::spawn(move || {
            let _held = poisoner.lock().unwrap();
            panic!("poison the folder's lock");
        })
        .join();
        assert_eq!(lock(&folder, "folder").map(|_| ()), Err("folder lock poisoned".to_string()));
        assert!(lock(&Mutex::new(1), "engine").is_ok());
    }

    #[test]
    fn the_track_the_app_shows_until_another_is_chosen_is_the_first() {
        let mut session = demo_session();
        session.change_track(TrackChange::Add { name: None, sound: "bass" }).unwrap();
        let project = page_json(ProjectView::of(&session));
        assert_eq!(project["trackId"], project["tracks"][0]["id"]);
        assert_eq!(project["tracks"][1]["name"], "Track 2");
    }
}
