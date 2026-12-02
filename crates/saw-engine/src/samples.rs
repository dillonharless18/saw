use crate::gains::Gains;
use crate::regions::{RegionKey, SequenceRegion, the_region_read_as};
use crate::route::Route;
use crate::sample_buffer::SampleBuffer;
use crate::stereo::Stereo;

pub const SAMPLE_VOICES: usize = 32;
const EDGE_FADE_SECONDS: f32 = 0.003;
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
    released_left: f32,
    last: Stereo,
}

impl Reading {
    fn of(region: &SequenceRegion, frame: u64) -> Self {
        Self {
            key: region.key,
            buffer: region.buffer.clone(),
            route: Route::Track(region.level_slot),
            read_at: region.source_at(frame),
            source_end: region.source_end(),
            heard_for: 0,
            held: true,
            released_left: FULL,
            last: Stereo::SILENCE,
        }
    }

    fn holds(&self, region: &SequenceRegion) -> bool {
        self.held && region.is_the_one_read_as(self.key, &self.buffer)
    }

    fn reads_on_in(&self, region: &SequenceRegion) -> bool {
        self.held && region.source_end() > self.read_at
    }

    fn kept_as(&mut self, region: Option<&SequenceRegion>, rerouted: impl Fn(Route, u32) -> Route) {
        match region.filter(|region| self.reads_on_in(region)) {
            Some(region) => {
                self.source_end = region.source_end();
                self.route = self.route.moved_to(region.level_slot);
            }
            None => {
                self.held = false;
                self.route = rerouted(self.route, self.key.track);
            }
        }
    }

    fn next_sample(&mut self, fade: &EdgeFade) -> Stereo {
        let frame = self.buffer.frames().get(self.read_at).copied().unwrap_or(Stereo::SILENCE);
        let gain = fade.at_edges(self.heard_for, self.source_end.saturating_sub(self.read_at)) * self.released_left;
        self.last = frame * gain;
        self.read_at += 1;
        self.heard_for += 1;
        if !self.held {
            self.released_left = fade.fallen_once(self.released_left);
        }
        self.last
    }

    fn is_over(&self) -> bool {
        self.read_at >= self.source_end || self.released_left == GONE
    }
}

struct Voice {
    reading: Option<Reading>,
    replaced: Stereo,
    replaced_left: f32,
}

impl Voice {
    const IDLE: Voice = Voice {
        reading: None,
        replaced: Stereo::SILENCE,
        replaced_left: GONE,
    };

    fn sounds(&self) -> bool {
        self.reading.is_some() || self.replaced_left > GONE
    }

    fn heard_in_the_mix(&self, heard_at: impl Fn(Route) -> Gains) -> Stereo {
        let reading = self.reading.as_ref().map_or(Stereo::SILENCE, |r| r.last * heard_at(r.route));
        reading + self.replaced * self.replaced_left
    }

    fn missed_if_taken(&self) -> HowMissed {
        self.reading.as_ref().map_or(HowMissed::IDLE, |r| HowMissed {
            held: r.held,
            left: r.released_left,
            heard_for: r.heard_for,
        })
    }

    fn take_for(&mut self, region: &SequenceRegion, frame: u64, heard_at: impl Fn(Route) -> Gains) {
        *self = Voice {
            replaced: self.heard_in_the_mix(heard_at),
            replaced_left: FULL,
            reading: Some(Reading::of(region, frame)),
        };
    }

    fn next_sample(&mut self, fade: &EdgeFade) -> [(Route, Stereo); 2] {
        let reading_heard = self.reading.as_mut().map_or((Route::AS_HEARD, Stereo::SILENCE), |r| (r.route, r.next_sample(fade)));
        if self.reading.as_ref().is_some_and(Reading::is_over) {
            self.reading = None;
        }
        let replaced = self.replaced * self.replaced_left;
        self.replaced_left = fade.fallen_once(self.replaced_left);
        [reading_heard, (Route::AS_HEARD, replaced)]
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
    fn at_edges(&self, heard_for: usize, left: usize) -> f32 {
        (heard_for as f32 / self.frames).min(left as f32 / self.frames).min(FULL)
    }

    fn fallen_once(&self, left: f32) -> f32 {
        (left - 1.0 / self.frames).max(GONE)
    }
}

pub struct SamplePlayer {
    voices: [Voice; SAMPLE_VOICES],
    fade: EdgeFade,
}

impl SamplePlayer {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            voices: [Voice::IDLE; SAMPLE_VOICES],
            fade: EdgeFade { frames: EDGE_FADE_SECONDS * sample_rate as f32 },
        }
    }

    pub fn start(&mut self, region: &SequenceRegion, frame: u64, heard_at: impl Fn(Route) -> Gains) {
        if self.holds(region) {
            return;
        }
        let place = self.voices.iter().position(|v| v.reading.is_none()).unwrap_or_else(|| missed_least(&self.voices));
        self.voices[place].take_for(region, frame, heard_at);
    }

    fn holds(&self, region: &SequenceRegion) -> bool {
        self.voices.iter().filter_map(|v| v.reading.as_ref()).any(|r| r.holds(region))
    }

    fn readings_mut(&mut self) -> impl Iterator<Item = &mut Reading> {
        self.voices.iter_mut().filter_map(|v| v.reading.as_mut())
    }

    pub fn retain(&mut self, regions: &[SequenceRegion], rerouted: impl Fn(Route, u32) -> Route + Copy) {
        for reading in self.readings_mut() {
            let region = the_region_read_as(regions, reading.key, &reading.buffer);
            reading.kept_as(region, rerouted);
        }
    }

    pub fn release_all(&mut self) {
        for reading in self.readings_mut() {
            reading.held = false;
        }
    }

    pub fn reset(&mut self) {
        self.voices = [Voice::IDLE; SAMPLE_VOICES];
    }

    pub fn next_samples(&mut self) -> impl Iterator<Item = (Route, Stereo)> + '_ {
        let fade = &self.fade;
        self.voices.iter_mut().filter(|v| v.sounds()).flat_map(move |v| v.next_sample(fade))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::{AudioRegion, regions_in_frames};
    use crate::route::given::{every_track_rerouted, heard_at};
    use saw_core::TrackId;

    const SAMPLE_RATE: u32 = 48_000;
    const FADE: usize = 144;
    const TRACK: u32 = 1;
    const SLOT: usize = 0;
    const LOUD: f32 = 0.5;
    const AT_REST: [f32; 1] = [1.0];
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

    #[test]
    fn a_voice_rises_from_nothing_into_its_start_falls_to_nothing_into_its_end_and_is_full_between() {
        let fade = fade();
        assert_eq!(fade.at_edges(0, LONG), 0.0);
        assert_eq!(fade.at_edges(FADE / 2, LONG), 0.5);
        assert_eq!(fade.at_edges(FADE, LONG), FULL);
        assert_eq!(fade.at_edges(LONG, FADE), FULL);
        assert_eq!(fade.at_edges(LONG, FADE / 4), 0.25);
        assert_eq!(fade.at_edges(FADE / 2, FADE / 4), 0.25);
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
        player.start(&regions[0], 0, heard_at(&AT_REST));
        player.start(&regions[0], 0, heard_at(&AT_REST));

        assert_eq!(player.voices.iter().filter(|v| v.reading.is_some()).count(), 1);
    }

    #[test]
    fn a_voice_taken_from_a_full_pool_fades_what_it_was_playing_out_on_the_leftover_path() {
        let buffer = loud();
        let regions = regions(SAMPLE_VOICES + 1, &buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        for region in &regions[..SAMPLE_VOICES] {
            player.start(region, region.start_frame, heard_at(&AT_REST));
        }
        for _ in 0..LONG / 2 {
            mixed(&mut player);
        }
        let full = SAMPLE_VOICES as f32 * LOUD;
        assert_eq!(mixed(&mut player), Stereo::centred(full));

        player.start(&regions[SAMPLE_VOICES], regions[SAMPLE_VOICES].start_frame, heard_at(&AT_REST));
        let after: Vec<f32> = (0..2 * FADE).map(|_| mixed(&mut player).left).collect();

        assert_eq!(after[0], full);
        assert!(after.windows(2).all(|w| w[1] <= w[0] + LOUD / FADE as f32));
        assert!(after.windows(2).all(|w| (w[1] - w[0]).abs() <= 2.0 * LOUD / FADE as f32));
        assert_eq!(after[FADE + 1], full);
        assert_eq!(player.voices[0].replaced_left, GONE);
    }

    #[test]
    fn a_voice_whose_region_a_load_took_away_dies_away_at_the_level_its_track_had() {
        let buffer = loud();
        let regions = regions(1, &buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        player.start(&regions[0], 0, heard_at(&AT_REST));

        player.retain(&[], every_track_rerouted(None, &[Gains::both(0.5)]));

        let reading = player.voices[0].reading.as_ref().unwrap();
        assert_eq!((reading.held, reading.route), (false, Route::Leftover(Gains::both(0.5))));
    }

    #[test]
    fn a_kept_voice_takes_its_regions_new_end_and_slot_and_one_cut_short_behind_it_is_released() {
        let buffer = loud();
        let mut regions = regions(1, &buffer);
        let mut player = SamplePlayer::new(SAMPLE_RATE);
        player.start(&regions[0], 100, heard_at(&AT_REST));

        regions[0].level_slot = 2;
        regions[0].end_frame = 500;
        player.retain(&regions, every_track_rerouted(Some(2), &[Gains::UNITY]));
        let kept = player.voices[0].reading.as_ref().map(|r| (r.held, r.source_end, r.route));
        regions[0].end_frame = 100;
        player.retain(&regions, every_track_rerouted(Some(2), &[Gains::UNITY]));
        let cut_short = player.voices[0].reading.as_ref().map(|r| r.held);

        assert_eq!(kept, Some((true, 500, Route::Track(2))));
        assert_eq!(cut_short, Some(false));
    }
}
