use std::collections::BTreeMap;
use std::ops::Range;

use saw_core::{Arrangement, Automated, AutomationPoint, BringBackError, Changed, Clip, ClipContent, ClipId, ClipOnTimeline, Command, CommandError, Curve, CurveEdit, Cycling, Hearing, KINDS_OF_CHANGE, Key, KeptNow, KindOfChange, Locks, Lyric, MissingAudio, Note, NoteId, NoteRef, Output, PADS, Pad, PaneWidths, Part, PickedRow, PlaceMark, PluginRef, Project, ProjectLens, Proposal, REST_VOLUME, RecordInput, SOUNDS, Section, SectionId, SectionKind, Session, Sound, StripKey, TimeSignature, TimelineNote, ToolbarItem, Track, TrackColour, TrackHeads, TrackId, TrackJoins, TrackSetting, Variation, Which, WhySetAside, WordStresses};
use serde::{Deserialize, Serialize};

use crate::built_in_effects::as_added;
use crate::effect_knobs::{EffectKnobsView, effect_knobs_of};
use crate::effect_helpers::{effects_of, slots_of, switches_of};
use crate::setting_the_tone::KeptTone;
use crate::{editions, sound_called, sound_settings_page, waveforms};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectView {
    pub(crate) edition: u64,
    pub(crate) tempo_bpm: f64,
    pub(crate) time_signature: TimeSignatureDto,
    pub(crate) ticks_per_beat: u64,
    pub(crate) ticks_per_bar: u64,
    pub(crate) length_bars: u32,
    pub(crate) length_ticks: u64,
    pub(crate) cycle_range: TickRange,
    pub(crate) cycle_on: bool,
    pub(crate) key: Option<KeyView>,
    pub(crate) tracks: Vec<TrackView>,
    pub(crate) buses: Vec<BusView>,
    pub(crate) others_shown: bool,
    pub(crate) clips_shown: bool,
    pub(crate) sound_menus: bool,
    pub(crate) grid_ticks: u64,
    pub(crate) toolbar_hidden: Vec<ToolbarItem>,
    pub(crate) track_heads: TrackHeads,
    pub(crate) pane_widths: PaneWidths,
    pub(crate) song_map_height: u16,
    pub(crate) arrangement: Arrangement,
    pub(crate) sections: Vec<SectionView>,
    pub(crate) record_input: RecordInput,
    pub(crate) key_snap: bool,
    pub(crate) metronome_on: bool,
    pub(crate) count_in_on: bool,
    pub(crate) record_snap: bool,
    pub(crate) lens: Option<ProjectLens>,
    pub(crate) tone: Option<KeptTone>,
    pub(crate) song_stresses: WordStresses,
    pub(crate) stress_overrides: BTreeMap<String, BTreeMap<String, String>>,
    pub(crate) syllable_splits: BTreeMap<String, BTreeMap<String, String>>,
    pub(crate) word_ways: BTreeMap<String, BTreeMap<String, String>>,
    pub(crate) place_stresses: Vec<PlaceStressView>,
    pub(crate) master_volume: u8,
    pub(crate) master_volume_curve: Vec<CurvePointView>,
    pub(crate) master_effects: Vec<String>,
    pub(crate) master_effects_on: Vec<bool>,
    pub(crate) master_effect_slots: Vec<u32>,
    pub(crate) effect_knobs: Vec<EffectKnobsView>,
    pub(crate) rest_volume: f32,
    pub(crate) sounds: Vec<SoundView>,
    pub(crate) pads: Vec<PadView>,
    pub(crate) kinds_of_change: Vec<KindOfChangeView>,
    pub(crate) track_id: Option<u32>,
    pub(crate) notes: Vec<NoteView>,
    pub(crate) repeats: Vec<RepeatView>,
    pub(crate) proposal: Option<ProposalView>,
    pub(crate) set_aside: Vec<SetAsideView>,
    pub(crate) done_steps: Vec<u64>,
    pub(crate) redo_step: Option<u64>,
    pub(crate) unsaved: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KeyView {
    pub(crate) root: u8,
    pub(crate) scale: &'static str,
    pub(crate) pitch_classes: Vec<u8>,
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
pub(crate) struct ScaleView {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
}

#[derive(Deserialize)]
pub(crate) struct KeyDto {
    pub(crate) root: u8,
    pub(crate) scale: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProposalView {
    pub(crate) id: u32,
    pub(crate) variations: Vec<VariationView>,
    pub(crate) picked_for_all: Option<usize>,
    pub(crate) tracks: Vec<PickRowView>,
    pub(crate) parts: Vec<PartView>,
    pub(crate) hearing: HearingDto,
    pub(crate) not_applied: Option<String>,
    pub(crate) only_bars: Option<TickRange>,
    pub(crate) bars_accepted: Vec<TickRange>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PartView {
    pub(crate) track_id: u32,
    pub(crate) range: TickRange,
    pub(crate) removed: Vec<NoteRefDto>,
    pub(crate) added: Vec<ProposedNote>,
    pub(crate) clips: Vec<TickRange>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub(crate) enum HearingDto {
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
pub(crate) struct SetAsideView {
    pub(crate) id: u32,
    pub(crate) why: WhySetAsideDto,
    pub(crate) picked_for_all: Option<usize>,
    pub(crate) variations: Vec<VariationView>,
    pub(crate) tracks: Vec<PickRowView>,
    pub(crate) cant_bring_back: Option<String>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WhySetAsideDto {
    Rejected,
    HandEdit,
    Undo,
    Redo,
    Replaced,
    TrackChange,
    ClipChange,
    CutOff,
    Saved,
    LeftOut,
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
            WhySetAside::LeftOut => WhySetAsideDto::LeftOut,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct KindCountView {
    pub(crate) kind: &'static str,
    pub(crate) notes: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PickRowView {
    pub(crate) track_id: u32,
    pub(crate) picked: usize,
    pub(crate) left_out: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) kept_out: bool,
    pub(crate) name: String,
    pub(crate) notes: usize,
    pub(crate) kinds: Vec<KindCountView>,
    pub(crate) summary: String,
}

pub(crate) fn rows_of(proposal: &Proposal, locks: &Locks) -> Vec<PickRowView> {
    proposal.rows(locks).iter().map(PickRowView::of).collect()
}

impl PickRowView {
    pub(crate) fn of(row: &PickedRow) -> Self {
        let changed = row.part.map(|part| &part.changed);
        PickRowView {
            track_id: row.track.0,
            picked: row.picked,
            left_out: row.left_out,
            kept_out: row.kept_out,
            name: row.name.to_string(),
            notes: changed.map_or(0, |changed| changed.notes),
            kinds: changed.map_or(Vec::new(), KindCountView::all_of),
            summary: row.part.map_or(String::new(), |part| part.summary.clone()),
        }
    }
}

impl SetAsideView {
    pub(crate) fn of(kept_now: &KeptNow) -> Self {
        let kept = kept_now.kept;
        let proposal = kept_now.card();
        SetAsideView {
            id: proposal.id,
            why: kept.why.into(),
            picked_for_all: proposal.picked_for_every_track(),
            variations: proposal.variations.iter().map(VariationView::of).collect(),
            tracks: rows_of(proposal, &Locks::none()),
            cant_bring_back: kept_now.refusal().map(BringBackError::shown),
        }
    }
}

impl KindCountView {
    pub(crate) fn all_of(changed: &Changed) -> Vec<Self> {
        changed.kinds.iter().map(|count| KindCountView { kind: count.kind.name, notes: count.notes }).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VariationView {
    pub(crate) label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProposedNote {
    pub(crate) pitch: u8,
    pub(crate) start_tick: u64,
    pub(crate) duration_ticks: u64,
    pub(crate) velocity: u8,
    pub(crate) lyric: String,
}

impl ProposalView {
    pub(crate) fn of(session: &Session) -> Option<Self> {
        let proposal = session.proposal()?;
        Some(Self {
            hearing: session.hearing().into(),
            not_applied: session.not_applied().map(str::to_string),
            id: proposal.id,
            variations: proposal.variations.iter().map(VariationView::of).collect(),
            picked_for_all: proposal.picked_for_every_track(),
            tracks: rows_of(proposal, &session.project().locks()),
            parts: session.parts_taken().iter().map(|part| PartView::of(part, session.project().clips_made_by(part))).collect(),
            only_bars: proposal.picks.bars().map(|(start, end)| TickRange::of(start..end)),
            bars_accepted: session.bars_accepted().into_iter().map(|(start, end)| TickRange::of(start..end)).collect(),
        })
    }
}

impl VariationView {
    pub(crate) fn of(variation: &Variation) -> Self {
        VariationView { label: variation.label.clone() }
    }
}

impl PartView {
    pub(crate) fn of(part: &Part, clips: Vec<Range<u64>>) -> Self {
        PartView {
            track_id: part.track.0,
            range: TickRange {
                start_tick: part.start_tick,
                end_tick: part.end_tick,
            },
            removed: part.removed.iter().copied().map(Into::into).collect(),
            added: part.added.iter().map(ProposedNote::of).collect(),
            clips: clips.into_iter().map(TickRange::of).collect(),
        }
    }
}

impl ProposedNote {
    pub(crate) fn of(note: &Note) -> Self {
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
pub(crate) struct TickRange {
    pub(crate) start_tick: u64,
    pub(crate) end_tick: u64,
}

impl TickRange {
    fn of(ticks: Range<u64>) -> Self {
        TickRange { start_tick: ticks.start, end_tick: ticks.end }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackView {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) sound: &'static str,
    pub(crate) sound_settings: Option<sound_settings_page::SoundSettingsDto>,
    pub(crate) glide_ms: u32,
    pub(crate) pan: i8,
    pub(crate) pan_curve: Vec<CurvePointView>,
    pub(crate) muted: bool,
    pub(crate) soloed: bool,
    pub(crate) volume: f32,
    pub(crate) volume_curve: Vec<CurvePointView>,
    pub(crate) shown_on_others: bool,
    pub(crate) shows_others: bool,
    pub(crate) folded: bool,
    pub(crate) colour: TrackColour,
    pub(crate) locked: bool,
    pub(crate) plugin: Option<String>,
    pub(crate) plugin_sound: Option<String>,
    pub(crate) effects: Vec<String>,
    pub(crate) effects_on: Vec<bool>,
    pub(crate) effect_slots: Vec<u32>,
    pub(crate) clips: Vec<ClipView>,
    pub(crate) output_bus: Option<u32>,
    pub(crate) sends: Vec<SendView>,
    pub(crate) buses_it_may_send_to: Vec<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SendView {
    pub(crate) bus_id: u32,
    pub(crate) amount: u8,
    pub(crate) curve: Vec<CurvePointView>,
}

impl SendView {
    fn all_of(strip: &saw_core::Strip) -> Vec<SendView> {
        strip.sends.iter().map(|send| SendView { bus_id: send.bus.0, amount: send.amount.percent(), curve: CurvePointView::all_of(&send.curve) }).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CurvePointView {
    pub(crate) tick: u64,
    pub(crate) value: f32,
    #[serde(skip_serializing_if = "saw_core::is_straight")]
    pub(crate) bend: f32,
}

impl CurvePointView {
    pub(crate) fn all_of(curve: &Curve) -> Vec<Self> {
        curve.points().iter().map(|point| CurvePointView { tick: point.tick, value: point.value, bend: point.bend }).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClipView {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) start_tick: u64,
    pub(crate) length_ticks: u64,
    pub(crate) end_tick: u64,
    pub(crate) loop_end_tick: u64,
    pub(crate) offset_ticks: u64,
    pub(crate) kind: ClipKindView,
    pub(crate) waveform: Option<waveforms::WaveformView>,
    pub(crate) audio_reach_tick: Option<u64>,
    pub(crate) fades: Option<FadesView>,
    pub(crate) crossfade: Option<CrossfadeView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CrossfadeView {
    pub(crate) next_clip_id: u32,
    pub(crate) join_tick: u64,
    pub(crate) heard_frames: u64,
    pub(crate) longest_frames: u64,
    pub(crate) rate: u32,
    pub(crate) refused: Option<String>,
}

impl CrossfadeView {
    fn of(joins: &TrackJoins, on: &ClipOnTimeline) -> Option<Self> {
        let join = joins.join_after(on.placement)?;
        Some(CrossfadeView {
            next_clip_id: join.next.0,
            join_tick: join.join_tick,
            heard_frames: join.heard_frames,
            longest_frames: join.longest_frames,
            rate: join.rate,
            refused: join.refused.map(|why| why.to_string()),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FadesView {
    pub(crate) in_frames: u64,
    pub(crate) out_frames: u64,
    pub(crate) rate: u32,
    pub(crate) room_frames: u64,
    pub(crate) crossfade_in_frames: u64,
    pub(crate) crossfade_out_frames: u64,
    pub(crate) sound_end_tick: u64,
}

impl FadesView {
    fn of(project: &Project, joins: &TrackJoins, on: &ClipOnTimeline) -> Option<Self> {
        let source = on.clip.audio_source()?;
        let crossfaded = joins.crossfaded_edges(on.placement);
        let room = source.fade_room(project.frame_at_tick(on.clip.length_ticks, source.rate));
        Some(FadesView {
            in_frames: source.fades.in_frames,
            out_frames: source.fades.out_frames,
            rate: source.rate,
            room_frames: room.saturating_sub(crossfaded.in_frames).saturating_sub(crossfaded.out_frames),
            crossfade_in_frames: crossfaded.in_frames,
            crossfade_out_frames: crossfaded.out_frames,
            sound_end_tick: project.tick_its_sound_stops(on)?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ClipKindView {
    Midi,
    Audio,
    MissingAudio,
}

impl ClipKindView {
    pub(crate) fn of(clip: &Clip, missing: &MissingAudio) -> Self {
        match clip.content {
            ClipContent::Midi { .. } => ClipKindView::Midi,
            ClipContent::Audio(_) if missing.silences(clip) => ClipKindView::MissingAudio,
            ClipContent::Audio(_) => ClipKindView::Audio,
        }
    }
}

impl ClipView {
    pub(crate) fn of(project: &Project, joins: &TrackJoins, on: ClipOnTimeline, missing: &MissingAudio) -> Self {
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
            fades: FadesView::of(project, joins, &on),
            crossfade: CrossfadeView::of(joins, &on),
        }
    }
}

fn clips_seen(project: &Project, track: &Track, missing: &MissingAudio) -> Vec<ClipView> {
    let joins = project.joins_on(track);
    project.clips_on(track).into_iter().map(|on| ClipView::of(project, &joins, on, missing)).collect()
}

pub(crate) fn offset_ticks_of(project: &Project, on: &ClipOnTimeline) -> u64 {
    match on.clip.audio_source() {
        Some(source) => project.tick_at_frame(source.trimmed_frames, source.rate),
        None => on.placement.offset_ticks,
    }
}

impl TrackView {
    pub(crate) fn of(project: &Project, track: &Track, missing: &MissingAudio) -> Self {
        TrackView {
            id: track.id.0,
            name: track.name.clone(),
            sound: track.kind.word(),
            sound_settings: track.sound_settings().map(Into::into),
            glide_ms: track.glide_time.ms(),
            pan: track.strip.pan.towards_the_right(),
            pan_curve: CurvePointView::all_of(&track.automation.pan),
            muted: track.strip.muted,
            soloed: track.strip.soloed,
            volume: track.strip.volume,
            volume_curve: CurvePointView::all_of(&track.automation.volume),
            shown_on_others: track.shown_on_others,
            shows_others: track.shows_others,
            folded: track.folded,
            colour: track.colour,
            locked: track.locked,
            plugin: track.instrument.as_ref().map(|plugin| plugin.id.clone()),
            plugin_sound: track.instrument.as_ref().and_then(saw_core::PluginRef::sound_name),
            effects: ids_of(&track.strip.effects),
            effects_on: track.strip.effects_on.clone(),
            effect_slots: slot_ids_of(project, StripKey::Track(track.id)),
            output_bus: track.output.bus().map(|bus| bus.0),
            sends: SendView::all_of(&track.strip),
            buses_it_may_send_to: project.buses_it_may_send_to(StripKey::Track(track.id)).into_iter().map(|bus| bus.0).collect(),
            clips: clips_seen(project, track, missing),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SectionView {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) kind: SectionKind,
    pub(crate) start_tick: u64,
    pub(crate) end_tick: u64,
}

impl SectionView {
    fn of(section: &Section) -> Self {
        SectionView { id: section.id.0, name: section.name.clone(), kind: section.kind(), start_tick: section.start_tick, end_tick: section.end_tick }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BusView {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) volume: f32,
    pub(crate) pan: i8,
    pub(crate) muted: bool,
    pub(crate) soloed: bool,
    pub(crate) kept_heard_by: Vec<String>,
    pub(crate) effects: Vec<String>,
    pub(crate) effects_on: Vec<bool>,
    pub(crate) effect_slots: Vec<u32>,
    pub(crate) sends: Vec<SendView>,
    pub(crate) buses_it_may_send_to: Vec<u32>,
}

impl BusView {
    fn all_of(project: &Project) -> Vec<BusView> {
        project
            .buses()
            .iter()
            .map(|bus| (bus, strips_named(project, &project.soloed_strips_keeping_heard(bus.id))))
            .map(|(bus, kept_heard_by)| BusView {
                id: bus.id.0,
                name: bus.name.clone(),
                volume: bus.strip.volume,
                pan: bus.strip.pan.towards_the_right(),
                muted: bus.strip.muted,
                soloed: bus.strip.soloed,
                kept_heard_by,
                effects: ids_of(&bus.strip.effects),
                effects_on: bus.strip.effects_on.clone(),
                effect_slots: slot_ids_of(project, StripKey::Bus(bus.id)),
                sends: SendView::all_of(&bus.strip),
                buses_it_may_send_to: project.buses_it_may_send_to(StripKey::Bus(bus.id)).into_iter().map(|to| to.0).collect(),
            })
            .collect()
    }
}

fn ids_of(effects: &[PluginRef]) -> Vec<String> {
    effects.iter().map(|effect| effect.id.clone()).collect()
}

fn slot_ids_of(project: &Project, strip: StripKey) -> Vec<u32> {
    slots_of(project, strip).into_iter().map(|slot| slot.0).collect()
}

fn strips_named(project: &Project, strips: &[StripKey]) -> Vec<String> {
    strips.iter().filter_map(|&strip| project.strip_name(strip)).map(str::to_string).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SoundView {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) kit: bool,
    pub(crate) one_note_at_a_time: bool,
    pub(crate) low_pitch: u8,
    pub(crate) high_pitch: u8,
    pub(crate) defaults: Option<sound_settings_page::SoundSettingsDto>,
}

impl SoundView {
    pub(crate) fn of(sound: &Sound) -> Self {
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
pub(crate) struct PadView {
    pub(crate) pitch: u8,
    pub(crate) name: &'static str,
}

impl PadView {
    pub(crate) fn of(pad: &Pad) -> Self {
        PadView {
            pitch: pad.pitch(),
            name: pad.name(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct KindOfChangeView {
    pub(crate) kind: &'static str,
    pub(crate) wording: &'static str,
}

impl KindOfChangeView {
    pub(crate) fn of(kind: &KindOfChange) -> Self {
        KindOfChangeView {
            kind: kind.name,
            wording: kind.wording,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum TrackSettingDto {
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
pub(crate) struct PlaceStressView {
    track_id: u32,
    clip_id: u32,
    note_id: u32,
    language: String,
    word: String,
    stresses: String,
}

impl PlaceStressView {
    fn of(mark: &PlaceMark) -> Self {
        PlaceStressView {
            track_id: mark.place.track.0,
            clip_id: mark.place.note.clip.0,
            note_id: mark.place.note.note.0,
            language: mark.language.clone(),
            word: mark.word.clone(),
            stresses: mark.stresses.clone(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NoteView {
    pub(crate) clip_id: u32,
    pub(crate) note_id: u32,
    pub(crate) track_id: u32,
    pub(crate) pitch: u8,
    pub(crate) start_tick: u64,
    pub(crate) duration_ticks: u64,
    pub(crate) velocity: u8,
    pub(crate) lyric: String,
}

impl NoteView {
    pub(crate) fn of(note: &TimelineNote) -> Self {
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
pub(crate) struct RepeatView {
    pub(crate) clip_id: u32,
    pub(crate) track_id: u32,
    pub(crate) pitch: u8,
    pub(crate) start_tick: u64,
    pub(crate) duration_ticks: u64,
    pub(crate) velocity: u8,
}

impl RepeatView {
    pub(crate) fn of(note: &TimelineNote) -> Self {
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
pub(crate) struct TimeSignatureDto {
    pub(crate) numerator: u8,
    pub(crate) denominator: u8,
}

impl ProjectView {
    pub(crate) fn of(session: &Session) -> Self {
        let project = session.project();
        let ts = project.time_signature();
        let (start_tick, end_tick) = project.loop_range();
        Self {
            edition: editions::next(),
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
            buses: BusView::all_of(project),
            others_shown: project.others_shown(),
            clips_shown: project.clips_shown(),
            sound_menus: project.sound_menus(),
            grid_ticks: project.grid().ticks(),
            toolbar_hidden: project.toolbar_hidden().to_vec(),
            track_heads: project.track_heads(),
            pane_widths: project.pane_widths(),
            song_map_height: project.song_map_height(),
            arrangement: session.arrangement(),
            sections: project.sections().in_song_order().iter().map(SectionView::of).collect(),
            record_input: project.record_input(),
            key_snap: project.key_snap(),
            metronome_on: project.metronome().is_on(),
            count_in_on: project.count_in().is_on(),
            record_snap: project.record_snap(),
            lens: project.lens().cloned(),
            tone: KeptTone::of(project),
            song_stresses: project.song_stresses().clone(),
            stress_overrides: project.stress_overrides().clone(),
            syllable_splits: project.syllable_splits().clone(),
            word_ways: project.word_ways().clone(),
            place_stresses: project.place_stresses().iter().map(PlaceStressView::of).collect(),
            master_volume: project.master_volume(),
            master_volume_curve: project.curve(Automated::MasterVolume).map(CurvePointView::all_of).unwrap_or_default(),
            master_effects: ids_of(effects_of(project, StripKey::Master)),
            master_effects_on: switches_of(project, StripKey::Master).to_vec(),
            master_effect_slots: slot_ids_of(project, StripKey::Master),
            effect_knobs: effect_knobs_of(session),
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
pub(crate) struct NoteRefDto {
    pub(crate) clip_id: u32,
    pub(crate) note_id: u32,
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

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(tag = "strip", rename_all = "camelCase")]
pub(crate) enum StripDto {
    Track { track: u32 },
    Bus { bus: u32 },
    Master,
}

impl StripDto {
    pub(crate) fn of(strip: StripKey) -> Self {
        match strip {
            StripKey::Track(track) => StripDto::Track { track: track.0 },
            StripKey::Bus(bus) => StripDto::Bus { bus: bus.0 },
            StripKey::Master => StripDto::Master,
        }
    }
}

impl From<StripDto> for StripKey {
    fn from(strip: StripDto) -> Self {
        match strip {
            StripDto::Track { track } => StripKey::Track(TrackId(track)),
            StripDto::Bus { bus } => StripKey::Bus(saw_core::BusId(bus)),
            StripDto::Master => StripKey::Master,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum CommandDto {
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
    SnapNoteEnds {
        notes: Vec<NoteRefDto>,
        step_ticks: u64,
    },
    SwingNotes {
        notes: Vec<NoteRefDto>,
        step_ticks: u64,
        percent: u32,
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
    SetTrackColour {
        track_id: u32,
        colour: TrackColour,
    },
    SetTrackLocked {
        track_id: u32,
        locked: bool,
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
    AddEffect {
        of: StripDto,
        plugin_id: String,
    },
    RemoveEffect {
        of: StripDto,
        place: usize,
    },
    MoveEffect {
        of: StripDto,
        place: usize,
        onto: StripDto,
        to_place: usize,
    },
    SwitchEffect {
        of: StripDto,
        place: usize,
        on: bool,
    },
    SetTrackPan {
        track_id: u32,
        pan: i8,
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
    SetTimeSignature {
        time_signature: TimeSignatureDto,
    },
    SetMasterVolume {
        percent: u8,
    },
    AddSection {
        name: String,
        start_tick: u64,
        end_tick: u64,
    },
    RenameSection {
        section_id: u32,
        name: String,
    },
    SetSectionRange {
        section_id: u32,
        start_tick: u64,
        end_tick: u64,
    },
    RemoveSection {
        section_id: u32,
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
    FadeClip {
        clip_id: u32,
        in_frames: u64,
        out_frames: u64,
    },
    CrossfadeClips {
        clip_id: u32,
        frames: u64,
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
    AddSend {
        of: StripDto,
        place: usize,
        bus_id: u32,
    },
    RemoveSend {
        of: StripDto,
        bus_id: u32,
    },
    SetSend {
        of: StripDto,
        bus_id: u32,
        amount: u8,
    },
    RenameBus {
        bus_id: u32,
        name: String,
    },
    RemoveBus {
        bus_id: u32,
    },
    RouteTrack {
        track_id: u32,
        bus_id: Option<u32>,
    },
    SetBusPan {
        bus_id: u32,
        pan: i8,
    },
}

#[derive(Deserialize)]
#[serde(tag = "setting", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum AutomatedDto {
    Volume { track_id: u32 },
    Pan { track_id: u32 },
    MasterVolume,
    Send { track_id: u32, bus_id: u32 },
    Control { of: StripDto, slot: u32, control: u32 },
}

impl From<AutomatedDto> for Automated {
    fn from(dto: AutomatedDto) -> Self {
        match dto {
            AutomatedDto::Volume { track_id } => Automated::Volume(TrackId(track_id)),
            AutomatedDto::Pan { track_id } => Automated::Pan(TrackId(track_id)),
            AutomatedDto::MasterVolume => Automated::MasterVolume,
            AutomatedDto::Send { track_id, bus_id } => Automated::Send { from: StripKey::Track(TrackId(track_id)), to: saw_core::BusId(bus_id) },
            AutomatedDto::Control { of, slot, control } => Automated::Control { strip: of.into(), effect: saw_core::EffectSlotId(slot), control: saw_core::ControlId(control) },
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum CurveEditDto {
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
pub(crate) struct PointNamedDto {
    pub(crate) tick: u64,
    pub(crate) which: WhichDto,
}

#[derive(Deserialize)]
pub(crate) struct CurvePointDto {
    pub(crate) tick: u64,
    pub(crate) value: f32,
    #[serde(default)]
    pub(crate) bend: f32,
}

pub(crate) fn named(points: Vec<PointNamedDto>) -> Vec<(u64, Which)> {
    points.into_iter().map(|point| (point.tick, point.which.into())).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WhichDto {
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
pub(crate) struct NoteVelocityDto {
    #[serde(flatten)]
    pub(crate) note: NoteRefDto,
    pub(crate) velocity: u8,
}

#[derive(Deserialize)]
pub(crate) struct NoteLyricDto {
    #[serde(flatten)]
    pub(crate) note: NoteRefDto,
    pub(crate) lyric: String,
}

pub(crate) fn lyric_of(text: &str) -> Result<Lyric, String> {
    Lyric::new(text).map_err(|refused| refused.to_string())
}

pub(crate) fn refs(notes: Vec<NoteRefDto>) -> Vec<NoteRef> {
    notes.into_iter().map(Into::into).collect()
}

const NOTHING_SENT_TO_A_NEW_SEND: u8 = 0;

fn output_to(bus: Option<u32>) -> Output {
    bus.map_or(Output::Master, |bus| Output::Bus(saw_core::BusId(bus)))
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
            CommandDto::SnapNoteEnds { notes, step_ticks } => Command::SnapNoteEnds {
                notes: refs(notes),
                step_ticks,
            },
            CommandDto::SwingNotes { notes, step_ticks, percent } => Command::SwingNotes {
                notes: refs(notes),
                step_ticks,
                percent,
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
            CommandDto::SetTimeSignature { time_signature } => Command::SetTimeSignature { time_signature: time_signature.asked()? },
            CommandDto::SetMasterVolume { percent } => Command::SetMasterVolume { percent },
            CommandDto::AddSection { name, start_tick, end_tick } => Command::AddSection { name, start_tick, end_tick },
            CommandDto::RenameSection { section_id, name } => Command::RenameSection { section: SectionId(section_id), name },
            CommandDto::SetSectionRange { section_id, start_tick, end_tick } => Command::SetSectionRange { section: SectionId(section_id), start_tick, end_tick },
            CommandDto::RemoveSection { section_id } => Command::RemoveSection { section: SectionId(section_id) },
            CommandDto::RenameTrack { track_id, name } => Command::RenameTrack {
                track: TrackId(track_id),
                name,
            },
            CommandDto::SetTrackColour { track_id, colour } => Command::SetTrackColour { track: TrackId(track_id), colour },
            CommandDto::SetTrackLocked { track_id, locked } => Command::SetTrackLocked { track: TrackId(track_id), locked },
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
            CommandDto::AddEffect { of, plugin_id } => Command::AddEffect { strip: of.into(), effect: as_added(plugin_id) },
            CommandDto::RemoveEffect { of, place } => Command::RemoveEffect { strip: of.into(), place },
            CommandDto::MoveEffect { of, place, onto, to_place } => {
                if (of == StripDto::Master) != (onto == StripDto::Master) {
                    return Err("an effect moves only along the master or between tracks".to_string());
                }
                Command::MoveEffect { strip: of.into(), place, to_strip: onto.into(), to_place }
            }
            CommandDto::SwitchEffect { of, place, on } => Command::SwitchEffect { strip: of.into(), place, on },
            CommandDto::SetGlideTime { track_id, ms } => Command::SetGlideTime { track: TrackId(track_id), ms },
            CommandDto::SetTrackPan { track_id, pan } => Command::SetTrackPan { track: TrackId(track_id), pan },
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
            CommandDto::FadeClip { clip_id, in_frames, out_frames } => Command::FadeClip { clip: ClipId(clip_id), fades: saw_core::Fades { in_frames, out_frames } },
            CommandDto::CrossfadeClips { clip_id, frames } => Command::CrossfadeClips { clip: ClipId(clip_id), frames },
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
            CommandDto::AddSend { of, place, bus_id } => Command::AddSend { strip: of.into(), place, bus: saw_core::BusId(bus_id), amount: NOTHING_SENT_TO_A_NEW_SEND },
            CommandDto::RemoveSend { of, bus_id } => Command::RemoveSend { strip: of.into(), bus: saw_core::BusId(bus_id) },
            CommandDto::SetSend { of, bus_id, amount } => Command::SetSend { strip: of.into(), bus: saw_core::BusId(bus_id), amount },
            CommandDto::RenameBus { bus_id, name } => Command::RenameBus { bus: saw_core::BusId(bus_id), name },
            CommandDto::RemoveBus { bus_id } => Command::RemoveBus { bus: saw_core::BusId(bus_id) },
            CommandDto::RouteTrack { track_id, bus_id } => Command::RouteTrack { track: TrackId(track_id), output: output_to(bus_id) },
            CommandDto::SetBusPan { bus_id, pan } => Command::SetBusPan { bus: saw_core::BusId(bus_id), pan },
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

pub(crate) fn commands_read(commands: Vec<CommandDto>) -> Result<Vec<Command>, String> {
    commands.into_iter().map(Command::try_from).collect()
}

#[derive(Serialize)]
pub(crate) struct EditResult {
    pub(crate) project: ProjectView,
    pub(crate) notes: Vec<NoteRefDto>,
}

impl TimeSignatureDto {
    pub(crate) fn asked(self) -> Result<TimeSignature, String> {
        TimeSignature::try_new(self.numerator, self.denominator).map_err(|e| e.to_string())
    }
}

impl EditResult {
    pub(crate) fn answered(outcome: Result<Vec<NoteRef>, CommandError>, project_now: Result<ProjectView, String>) -> Result<EditResult, String> {
        let touched = outcome.map_err(|e| e.to_string())?;
        Ok(EditResult {
            project: project_now?,
            notes: touched.into_iter().map(Into::into).collect(),
        })
    }
}
