use saw_core::{Metronome, Project, Session, TimeSignature};
use saw_engine::{AudioPool, AudioProcessor, Sequence};

use crate::testing::{app_state_on_an_engine, page_json};
use crate::{AppState, ProjectView, metronome_set, replace_session};

const SAMPLE_RATE: u32 = 48_000;
const AT_120_BPM: f64 = 120.0;
const SECONDS_A_MINUTE: f64 = 60.0;
const STEREO: usize = 2;
const A_BEAT_AT_120: usize = (SAMPLE_RATE as f64 * SECONDS_A_MINUTE / AT_120_BPM) as usize;
const HEARD: f32 = 1e-3;

struct Switched {
    state: AppState,
    processor: AudioProcessor,
}

fn silent_project() -> Project {
    Project::new(AT_120_BPM, TimeSignature::new(4, 4))
}

fn with_the_metronome(metronome: Metronome) -> Project {
    let mut project = silent_project();
    project.set_metronome(metronome);
    Project::from_file_text(&project.to_file_text()).expect("a saved project opens")
}

impl Switched {
    fn on_a_silent_project() -> Switched {
        let (state, processor) = app_state_on_an_engine(Session::new(silent_project()), SAMPLE_RATE);
        state.engine.lock().unwrap().load(Sequence::from_project(&silent_project(), SAMPLE_RATE));
        Switched { state, processor }
    }

    fn opened(&self, project: Project) {
        replace_session(&self.state, Session::new(project), None, AudioPool::new(SAMPLE_RATE)).unwrap();
    }

    fn loudest_over_a_beat_of_play(&mut self) -> f32 {
        self.state.engine.lock().unwrap().play();
        let mut out = vec![0.0; A_BEAT_AT_120 * STEREO];
        self.processor.process(&mut out, STEREO);
        self.state.engine.lock().unwrap().stop();
        let mut fading = vec![0.0; A_BEAT_AT_120 * STEREO];
        self.processor.process(&mut fading, STEREO);
        out.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }

    fn rewound(&mut self) {
        self.state.engine.lock().unwrap().seek(0);
    }
}

#[test]
fn a_silent_project_played_with_the_metronome_off_is_silent() {
    let mut switched = Switched::on_a_silent_project();

    let heard = switched.loudest_over_a_beat_of_play();

    assert!(heard < HEARD, "{heard}");
}

#[test]
fn switching_the_metronome_on_sends_the_engine_its_command_so_play_clicks() {
    let mut switched = Switched::on_a_silent_project();

    let view = page_json(metronome_set(&switched.state, Metronome::On).unwrap());
    let heard = switched.loudest_over_a_beat_of_play();

    assert_eq!(view["metronomeOn"], true);
    assert!(heard > HEARD, "{heard}");
}

#[test]
fn switching_the_metronome_off_again_silences_the_click() {
    let mut switched = Switched::on_a_silent_project();
    metronome_set(&switched.state, Metronome::On).unwrap();

    let view = page_json(metronome_set(&switched.state, Metronome::Off).unwrap());
    switched.rewound();
    let heard = switched.loudest_over_a_beat_of_play();

    assert_eq!(view["metronomeOn"], false);
    assert!(heard < HEARD, "{heard}");
}

#[test]
fn opening_a_project_saved_with_the_metronome_on_sends_the_engine_its_saved_state() {
    let mut switched = Switched::on_a_silent_project();

    switched.opened(with_the_metronome(Metronome::On));
    let heard = switched.loudest_over_a_beat_of_play();

    assert_eq!(page_json(ProjectView::of(&switched.state.session.lock().unwrap()))["metronomeOn"], true);
    assert!(heard > HEARD, "{heard}");
}

#[test]
fn opening_a_project_with_the_metronome_off_while_it_clicks_stops_the_click() {
    let mut switched = Switched::on_a_silent_project();
    metronome_set(&switched.state, Metronome::On).unwrap();

    switched.opened(with_the_metronome(Metronome::Off));
    let heard = switched.loudest_over_a_beat_of_play();

    assert!(heard < HEARD, "{heard}");
}
