use crate::used_up_to::UsedUpTo;
use crate::clip_fades::FadeWindow;
use crate::regions::{RegionKey, SequenceRegion, the_region_read_as};
use crate::route::{LeftBy, Route};
use crate::sample_buffer::SampleBuffer;
use crate::stereo::Stereo;

pub const SAMPLE_VOICES: usize = 32;
pub const EDGE_FADE_SECONDS: f32 = 0.003;
const FULL: f32 = 1.0;
const GONE: f32 = 0.0;

struct Reading {
    key: RegionKey,
    buffer: SampleBuffer,
    route: Route,
    read_at: usize,
    source_end: usize,
    heard_for: usize,
    held: bool,
    runs_on: bool,
    released_left: f32,
    last: Stereo,
    at_frame: u64,
    fade: FadeWindow,
    is_a_render: bool,
    rises_at_once: bool,
}

impl Reading {
    fn of(region: &SequenceRegion, frame: u64) -> Self {
        let read_at = region.source_at(frame);
        Self {
            key: region.key,
            buffer: region.buffer.clone(),
            route: Route::Track(region.level_slot),
            read_at,
            source_end: region.source_end(),
            heard_for: 0,
            held: true,
            runs_on: region.runs_on,
            released_left: FULL,
            last: Stereo::SILENCE,
            at_frame: frame,
            fade: region.fade,
            is_a_render: region.is_a_render,
            rises_at_once: region.is_a_render && read_at == 0,
        }
    }

    fn holds(&self, region: &SequenceRegion) -> bool {
        self.held && region.is_the_one_read_as(self.key, &self.buffer)
    }

    fn ends_into(&self, follows: RegionKey, region: &SequenceRegion) -> bool {
        self.held_at_its_seam() && self.key == follows && self.buffer.is(&region.buffer)
    }

    fn carry_on_into(&mut self, region: &SequenceRegion, frame: u64) {
        self.key = region.key;
        self.read_at = region.source_at(frame);
        self.source_end = region.source_end();
        self.runs_on = region.runs_on;
        self.route = self.route.moved_to(region.level_slot);
        self.at_frame = frame;
        self.fade = region.fade;
        self.is_a_render = region.is_a_render;
        self.rises_at_once = false;
    }

    fn reads_on_in(&self, region: &SequenceRegion, frame: u64) -> bool {
        self.held && region.source_end_for(self.read_at, frame) > self.read_at
    }

    fn in_step_with(&self, region: &SequenceRegion, frame: u64) -> bool {
        region.start_frame <= frame && region.source_at(frame) == self.read_at
    }

    fn kept_as(&mut self, region: Option<&SequenceRegion>, frame: u64, rerouted: impl Fn(Route, u32) -> Route) {
        match region.filter(|region| self.reads_on_in(region, frame)) {
            Some(region) => {
                self.source_end = region.source_end_for(self.read_at, frame);
                self.runs_on = region.runs_on && self.in_step_with(region, frame);
                self.route = self.route.moved_to(region.level_slot);
                self.fade = region.fade;
                self.at_frame = frame;
            }
            None => {
                self.held = false;
                self.route = rerouted(self.route, self.key.track);
            }
        }
    }

    fn next_sample(&mut self, fade: &EdgeFade) -> Stereo {
        let at_frame = self.at_frame;
        self.at_frame += 1;
        if self.held_at_its_seam() {
            self.runs_on = false;
            self.last = Stereo::SILENCE;
            return self.last;
        }
        if self.let_go_of_at_its_seam() {
            self.read_at = self.key.source_start;
        }
        let frame = self.buffer.frames().get(self.read_at).copied().unwrap_or(Stereo::SILENCE);
        let gain = self.edge_gain(fade) * self.released_left * self.fade.gain_at(at_frame);
        self.last = frame * gain;
        self.read_at += 1;
        self.heard_for += 1;
        if !self.held {
            self.released_left = fade.fallen_once(self.released_left);
        }
        self.last
    }

    fn edge_gain(&self, fade: &EdgeFade) -> f32 {
        let risen = if self.rises_at_once { FULL } else { fade.risen(self.heard_for) };
        if self.runs_on { risen } else { fade.at_edges(risen, self.source_end.saturating_sub(self.read_at)) }
    }

    fn rings_on(&self) -> bool {
        self.is_a_render && self.held && !self.runs_on && self.read_at < self.source_end
    }

    fn held_at_its_seam(&self) -> bool {
        self.held && self.runs_on && self.read_at >= self.source_end
    }

    fn let_go_of_at_its_seam(&self) -> bool {
        !self.held && self.runs_on && self.read_at >= self.source_end
    }

    fn is_over(&self) -> bool {
        (self.read_at >= self.source_end && !self.runs_on) || self.released_left == GONE
    }
}

struct Voice {
    reading: Option<Reading>,
    replaced: Stereo,
    replaced_left: f32,
    replaced_by: LeftBy,
}

impl Voice {
    const IDLE: Voice = Voice {
        reading: None,
        replaced: Stereo::SILENCE,
        replaced_left: GONE,
        replaced_by: LeftBy::NOTHING,
    };

    fn sounds(&self) -> bool {
        self.reading.is_some() || self.replaced_left > GONE
    }

    fn sound_on_its_strip(&self) -> Stereo {
        let reading = self.reading.as_ref().map_or(Stereo::SILENCE, |r| r.last);
        reading + self.replaced * self.replaced_left
    }

    fn missed_if_taken(&self) -> HowMissed {
        self.reading.as_ref().map_or(HowMissed::IDLE, |r| HowMissed {
            held: r.held,
            left: r.released_left,
            heard_for: r.heard_for,
        })
    }

    fn take(&mut self, reading: Reading) {
        *self = Voice {
            replaced: self.sound_on_its_strip(),
            replaced_left: FULL,
            replaced_by: self.reading.as_ref().map_or(self.replaced_by, |r| LeftBy::sound_on(r.route, r.key.track)),
            reading: Some(reading),
        };
    }

    fn next_sample(&mut self, fade: &EdgeFade) -> [(Route, Stereo); 2] {
        let reading_heard = self.reading.as_mut().map_or((Route::AS_HEARD, Stereo::SILENCE), |r| (r.route, r.next_sample(fade)));
        if self.reading.as_ref().is_some_and(Reading::is_over) {
            self.reading = None;
        }
        let replaced = self.replaced * self.replaced_left;
        self.replaced_left = fade.fallen_once(self.replaced_left);
        [reading_heard, (self.replaced_by.route, replaced)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct HowMissed {
    held: bool,
    left: f32,
    heard_for: usize,
}

impl HowMissed {
    const IDLE: HowMissed = HowMissed { held: false, left: GONE, heard_for: usize::MAX };

    fn against(self, other: HowMissed) -> std::cmp::Ordering {
        self.held.cmp(&other.held).then(self.left.total_cmp(&other.left)).then(other.heard_for.cmp(&self.heard_for))
    }
}

fn missed_least(voices: &[Voice]) -> usize {
    (0..voices.len())
        .min_by(|&a, &b| voices[a].missed_if_taken().against(voices[b].missed_if_taken()))
        .unwrap_or(0)
}

struct EdgeFade {
    frames: f32,
}

impl EdgeFade {
    fn risen(&self, heard_for: usize) -> f32 {
        (heard_for as f32 / self.frames).min(FULL)
    }

    fn at_edges(&self, risen: f32, left: usize) -> f32 {
        risen.min(left as f32 / self.frames)
    }

    fn fallen_once(&self, left: f32) -> f32 {
        (left - 1.0 / self.frames).max(GONE)
    }
}

pub struct SamplePlayer {
    voices: [Voice; SAMPLE_VOICES],
    reached: UsedUpTo,
    fade: EdgeFade,
}

impl SamplePlayer {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            voices: [Voice::IDLE; SAMPLE_VOICES],
            reached: UsedUpTo::NOTHING,
            fade: EdgeFade { frames: EDGE_FADE_SECONDS * sample_rate as f32 },
        }
    }

    pub fn start(&mut self, region: &SequenceRegion, frame: u64) {
        if self.holds(region) {
            return;
        }
        if let Some(reading) = region.follows.and_then(|follows| self.readings_mut().find(|reading| reading.ends_into(follows, region))) {
            reading.carry_on_into(region, frame);
            return;
        }
        self.take(Reading::of(region, frame));
    }

    fn take(&mut self, reading: Reading) {
        let place = self.voices.iter().position(|v| v.reading.is_none()).unwrap_or_else(|| missed_least(&self.voices));
        self.reached.mark(place);
        self.voices[place].take(reading);
    }

    pub fn hand_over_what_rings_on(&mut self, to: &mut SamplePlayer) {
        for voice in &mut self.voices {
            if let Some(reading) = voice.reading.take_if(|reading| reading.rings_on()) {
                to.take(reading);
            }
        }
    }

    fn holds(&self, region: &SequenceRegion) -> bool {
        self.voices.iter().filter_map(|v| v.reading.as_ref()).any(|r| r.holds(region))
    }

    fn readings_mut(&mut self) -> impl Iterator<Item = &mut Reading> {
        self.voices.iter_mut().filter_map(|v| v.reading.as_mut())
    }

    pub fn retain(&mut self, regions: &[SequenceRegion], frame: u64, rerouted: impl Fn(Route, u32) -> Route + Copy) {
        for voice in self.voices.iter_mut() {
            voice.replaced_by = voice.replaced_by.rerouted(rerouted);
            if let Some(reading) = voice.reading.as_mut() {
                let region = the_region_read_as(regions, reading.key, &reading.buffer);
                reading.kept_as(region, frame, rerouted);
            }
        }
    }

    pub fn reroute(&mut self, rerouted: impl Fn(Route, u32) -> Route + Copy) {
        for voice in self.voices.iter_mut() {
            voice.replaced_by = voice.replaced_by.rerouted(rerouted);
            if let Some(reading) = voice.reading.as_mut() {
                reading.route = rerouted(reading.route, reading.key.track);
            }
        }
    }

    pub fn release_all(&mut self) {
        for reading in self.readings_mut() {
            reading.held = false;
        }
    }

    pub fn release_the_track(&mut self, track: u32) {
        for reading in self.readings_mut().filter(|reading| reading.key.track == track) {
            reading.held = false;
        }
    }

    pub fn is_silent(&self) -> bool {
        !self.voices.iter().any(Voice::sounds)
    }

    pub fn reset(&mut self) {
        self.voices = [Voice::IDLE; SAMPLE_VOICES];
        self.reached = UsedUpTo::NOTHING;
    }

    pub fn next_samples(&mut self) -> impl Iterator<Item = (Route, Stereo)> + '_ {
        let fade = &self.fade;
        self.reached.of_mut(&mut self.voices).iter_mut().filter(|v| v.sounds()).flat_map(move |v| v.next_sample(fade))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::{AudioRegion, regions_in_frames};
    use crate::route::SentAs;
    use crate::gains::Gains;
    use crate::route::given::{LOAD, every_track_rerouted, heard_at};
    use crate::strips::StripLevels;
    use saw_core::TrackId;

    const SAMPLE_RATE: u32 = 48_000;
    const FADE: usize = 144;
    const TRACK: u32 = 1;
    const SLOT: usize = 0;
    const LOUD: f32 = 0.5;
    const AT_REST: [f32; 1] = [1.0];
    const HALF_WAY: StripLevels = StripLevels { gains: Gains::both(0.5), ..StripLevels::UNITY };
    const LONG: usize = 10_000;

    fn fade() -> EdgeFade {
        EdgeFade { frames: FADE as f32 }
    }

    fn regions(count: usize, buffer: &SampleBuffer) -> Vec<SequenceRegion> {
        let regions: Vec<AudioRegion> = (0..count)
            .map(|n| AudioRegion {
                track: TrackId(TRACK),
                start_tick: n as u64,
                end_tick: LONG as u64,
                buffer: buffer.clone(),
                source_start: 0,
                source_frames: LONG,
                repeat: false,
                fades: crate::clip_fades::RegionFades::NONE,
            })
            .collect();
        regions_in_frames(&regions, |tick| tick, |_| Some(SLOT))
    }

    fn loud() -> SampleBuffer {
        SampleBuffer::new(vec![Stereo::centred(LOUD); LONG])
    }

    fn mixed(player: &mut SamplePlayer) -> Stereo {
        player.next_samples().map(|(route, sample)| sample * heard_at(&AT_REST)(route)).sum()
    }

    #[test]
    fn the_edge_fade_lasts_three_ms_at_the_device_rate() {
        assert_eq!(SamplePlayer::new(SAMPLE_RATE).fade.frames as usize, FADE);
    }

    fn a_region_reading(buffer: &SampleBuffer, source_start: usize, is_a_render: bool) -> SequenceRegion {
        let fades = crate::clip_fades::RegionFades { is_a_render, ..crate::clip_fades::RegionFades::NONE };
        let region = AudioRegion { track: TrackId(TRACK), start_tick: 0, end_tick: LONG as u64, buffer: buffer.clone(), source_start, source_frames: LONG - source_start, repeat: false, fades };
        regions_in_frames(&[region], |tick| tick, |_| Some(SLOT)).remove(0)
    }

    fn first_heard(region: &SequenceRegion, from: u64) -> f32 {
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        player.start(region, from);
        mixed(&mut player).left
    }

    #[test]
    fn a_render_read_from_its_files_first_frame_is_heard_at_once_and_any_other_reading_rises_over_3_ms() {
        let buffer = loud();

        assert_eq!(first_heard(&a_region_reading(&buffer, 0, true), 0), LOUD, "a render from its first frame");
        assert_eq!(first_heard(&a_region_reading(&buffer, 0, false), 0), 0.0, "imported audio from its first frame");
        assert_eq!(first_heard(&a_region_reading(&buffer, FADE, true), 0), 0.0, "a render trimmed or split");
        assert_eq!(first_heard(&a_region_reading(&buffer, 0, true), FADE as u64), 0.0, "a render started part way, as after a seek");
    }

    #[test]
    fn a_voice_rises_from_nothing_into_its_start_falls_to_nothing_into_its_end_and_is_full_between() {
        let fade = fade();
        assert_eq!(fade.at_edges(fade.risen(0), LONG), 0.0);
        assert_eq!(fade.at_edges(fade.risen(FADE / 2), LONG), 0.5);
        assert_eq!(fade.at_edges(fade.risen(FADE), LONG), FULL);
        assert_eq!(fade.at_edges(fade.risen(LONG), FADE), FULL);
        assert_eq!(fade.at_edges(fade.risen(LONG), FADE / 4), 0.25);
        assert_eq!(fade.at_edges(fade.risen(FADE / 2), FADE / 4), 0.25);
    }

    #[test]
    fn a_release_falls_by_one_fade_step_a_frame_and_stops_at_nothing() {
        let fade = fade();
        assert_eq!(fade.fallen_once(FULL), FULL - 1.0 / FADE as f32);
        assert_eq!(fade.fallen_once(0.1 / FADE as f32), GONE);
    }

    fn reading(held: bool, released_left: f32, heard_for: usize) -> Voice {
        let buffer = loud();
        let region = &regions(1, &buffer)[0];
        Voice {
            reading: Some(Reading { held, released_left, heard_for, ..Reading::of(region, 0) }),
            ..Voice::IDLE
        }
    }

    #[test]
    fn a_full_pool_gives_up_the_quietest_released_voice_before_any_held_one() {
        let voices = [reading(true, FULL, 9), reading(false, 0.5, 1), reading(false, 0.25, 1), reading(true, FULL, 9)];
        assert_eq!(missed_least(&voices), 2);
    }

    #[test]
    fn of_held_voices_a_full_pool_gives_up_the_one_heard_longest() {
        let all_held = [reading(true, FULL, 5), reading(true, FULL, 50), reading(true, FULL, 20)];
        assert_eq!(missed_least(&all_held), 1);
    }

    #[test]
    fn a_region_already_held_is_not_started_again() {
        let buffer = loud();
        let regions = regions(1, &buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        player.start(&regions[0], 0);
        player.start(&regions[0], 0);

        assert_eq!(player.voices.iter().filter(|v| v.reading.is_some()).count(), 1);
    }

    #[test]
    fn a_voice_taken_from_a_full_pool_fades_what_it_was_playing_out_on_the_leftover_path() {
        let buffer = loud();
        let regions = regions(SAMPLE_VOICES + 1, &buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        for region in &regions[..SAMPLE_VOICES] {
            player.start(region, region.start_frame);
        }
        for _ in 0..LONG / 2 {
            mixed(&mut player);
        }
        let full = SAMPLE_VOICES as f32 * LOUD;
        assert_eq!(mixed(&mut player), Stereo::centred(full));

        player.start(&regions[SAMPLE_VOICES], regions[SAMPLE_VOICES].start_frame);
        let after: Vec<f32> = (0..2 * FADE).map(|_| mixed(&mut player).left).collect();

        assert_eq!(after[0], full);
        assert!(after.windows(2).all(|w| w[1] <= w[0] + LOUD / FADE as f32));
        assert!(after.windows(2).all(|w| (w[1] - w[0]).abs() <= 2.0 * LOUD / FADE as f32));
        assert_eq!(after[FADE + 1], full);
        assert_eq!(player.voices[0].replaced_left, GONE);
    }

    #[test]
    fn a_replaced_reading_fades_out_on_its_own_tracks_strip_and_a_load_reroutes_it_as_that_track() {
        let buffer = loud();
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        player.voices = std::array::from_fn(|_| reading(true, FULL, 1));
        let taking_over = &regions(2, &buffer)[1];
        player.start(taking_over, taking_over.start_frame);

        let heard: Vec<(Route, Stereo)> = player.voices[0].next_sample(&fade()).into();
        assert_eq!(heard[1].0, Route::Track(SLOT));

        player.retain(&[], 0, every_track_rerouted(Some(3), &[StripLevels::UNITY]));
        assert_eq!(player.voices[0].replaced_by.route, Route::Track(3));
        player.retain(&[], 0, every_track_rerouted(None, &[StripLevels::UNITY; 4]));
        assert_eq!(player.voices[0].replaced_by.route, Route::Leftover(StripLevels::UNITY, SentAs::Deleted { slot: 3, at_load: LOAD }));
    }

    #[test]
    fn a_voice_whose_region_a_load_took_away_dies_away_at_the_level_its_track_had() {
        let buffer = loud();
        let regions = regions(1, &buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        player.start(&regions[0], 0);

        player.retain(&[], 0, every_track_rerouted(None, &[HALF_WAY]));

        let reading = player.voices[0].reading.as_ref().unwrap();
        assert_eq!((reading.held, reading.route), (false, Route::Leftover(HALF_WAY, SentAs::Deleted { slot: 0, at_load: LOAD })));
    }

    fn ends_at(region: &mut SequenceRegion, frame: u64) {
        region.end_frame = frame;
        region.clip_end_frame = frame;
    }

    #[test]
    fn a_kept_voice_takes_its_regions_new_end_and_slot_and_one_cut_short_behind_it_is_released() {
        let buffer = loud();
        let mut regions = regions(1, &buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        player.start(&regions[0], 100);

        regions[0].level_slot = 2;
        ends_at(&mut regions[0], 500);
        player.retain(&regions, 100, every_track_rerouted(Some(2), &[StripLevels::UNITY]));
        let kept = player.voices[0].reading.as_ref().map(|r| (r.held, r.source_end, r.route));
        ends_at(&mut regions[0], 100);
        player.retain(&regions, 100, every_track_rerouted(Some(2), &[StripLevels::UNITY]));
        let cut_short = player.voices[0].reading.as_ref().map(|r| r.held);

        assert_eq!(kept, Some((true, 500, Route::Track(2))));
        assert_eq!(cut_short, Some(false));
    }

    const ONE_TIME_THROUGH: usize = 1_000;

    fn twice_through(buffer: &SampleBuffer) -> Vec<SequenceRegion> {
        let time_through = |start_tick: u64, repeat: bool| AudioRegion {
            track: TrackId(TRACK),
            start_tick,
            end_tick: start_tick + ONE_TIME_THROUGH as u64,
            buffer: buffer.clone(),
            source_start: 0,
            source_frames: ONE_TIME_THROUGH,
            repeat,
            fades: crate::clip_fades::RegionFades::NONE,
        };
        regions_in_frames(&[time_through(0, false), time_through(ONE_TIME_THROUGH as u64, true)], |tick| tick, |_| Some(SLOT))
    }

    fn played_through(player: &mut SamplePlayer, regions: &[SequenceRegion], frames: std::ops::Range<u64>) -> Vec<f32> {
        frames
            .map(|frame| {
                for region in regions.iter().filter(|region| region.start_frame == frame) {
                    player.start(region, frame);
                }
                mixed(player).left
            })
            .collect()
    }

    fn voices_reading(player: &SamplePlayer) -> usize {
        player.voices.iter().filter(|v| v.reading.is_some()).count()
    }

    #[test]
    fn a_time_through_runs_straight_on_into_its_repeat_on_the_same_voice_with_no_fade_at_the_seam() {
        let buffer = loud();
        let regions = twice_through(&buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);

        let heard = played_through(&mut player, &regions, 0..2 * ONE_TIME_THROUGH as u64);

        assert_eq!(heard[0], 0.0, "the first time through fades in");
        assert!(heard[FADE..2 * ONE_TIME_THROUGH - FADE].iter().all(|level| *level == LOUD), "no dip at the seam: {:?}", &heard[ONE_TIME_THROUGH - 2..ONE_TIME_THROUGH + 2]);
        assert!(heard[2 * ONE_TIME_THROUGH - 1] < LOUD / FADE as f32 * 1.5, "the repeat fades out at its end");
        assert_eq!(voices_reading(&player), 0);
    }

    #[test]
    fn at_the_seam_one_voice_reads_the_repeat_from_the_start_of_its_audio() {
        let buffer = loud();
        let regions = twice_through(&buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);

        played_through(&mut player, &regions, 0..ONE_TIME_THROUGH as u64 + 1);

        let reading = player.voices.iter().find_map(|v| v.reading.as_ref()).unwrap();
        assert_eq!(voices_reading(&player), 1);
        assert_eq!((reading.key, reading.read_at, reading.heard_for), (regions[1].key, 1, ONE_TIME_THROUGH + 1));
    }

    #[test]
    fn a_repeat_started_with_no_time_through_before_it_playing_fades_in() {
        let buffer = loud();
        let regions = twice_through(&buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);

        let heard = played_through(&mut player, &regions[1..], ONE_TIME_THROUGH as u64..ONE_TIME_THROUGH as u64 + FADE as u64);

        assert_eq!(heard[0], 0.0);
        assert!(heard.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn a_time_through_let_go_of_at_its_seam_where_its_file_ends_fades_out_reading_on_into_its_repeat() {
        let just_one_time_through = SampleBuffer::new(vec![Stereo::centred(LOUD); ONE_TIME_THROUGH]);
        let regions = twice_through(&just_one_time_through);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        played_through(&mut player, &regions[..1], 0..ONE_TIME_THROUGH as u64);

        player.release_all();
        let after: Vec<f32> = (0..FADE + 2).map(|_| mixed(&mut player).left).collect();

        assert!((after[0] - LOUD).abs() <= LOUD / FADE as f32 + f32::EPSILON, "{}", after[0]);
        assert!(after.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] <= 2.0 * LOUD / FADE as f32));
        assert_eq!(after[FADE + 1], 0.0);
        assert_eq!(voices_reading(&player), 0);
    }

    fn the_reading(player: &SamplePlayer) -> &Reading {
        player.voices.iter().find_map(|v| v.reading.as_ref()).unwrap()
    }

    #[test]
    fn after_a_load_a_time_through_runs_on_into_its_repeat_only_while_it_reads_in_step_with_its_region() {
        let buffer = loud();
        let mut regions = twice_through(&buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        played_through(&mut player, &regions[..1], 0..500);

        player.retain(&regions, 500, every_track_rerouted(Some(SLOT), &[StripLevels::UNITY]));
        let in_step = the_reading(&player).runs_on;
        regions[0].start_frame = 100;
        player.retain(&regions, 500, every_track_rerouted(Some(SLOT), &[StripLevels::UNITY]));
        let out_of_step = the_reading(&player).runs_on;

        assert_eq!((in_step, out_of_step), (true, false));
    }

    #[test]
    fn a_time_through_held_at_its_seam_whose_repeat_never_comes_ends_there() {
        let buffer = loud();
        let regions = twice_through(&buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        played_through(&mut player, &regions[..1], 0..ONE_TIME_THROUGH as u64);

        assert_eq!(mixed(&mut player).left, 0.0);
        assert_eq!(voices_reading(&player), 0);
    }
}
