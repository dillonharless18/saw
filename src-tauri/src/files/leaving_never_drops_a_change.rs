use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::time::Instant;

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestError, TestRng, TestRunner};
use saw_core::{Command, Project, Session, TimeSignature};
use saw_disk as disk;
use saw_mcp::OpenSession;

use super::{opened_choosing, reverted, save_in};
use crate::backups::RevertAsked;
use crate::leaving::settled_to_leave_showing;
use crate::let_go::reference::{Change, Changes, Leaving, Song};
use crate::let_go::{LetGo, NotLeft};
use crate::outside_apps::OpenProject;
use crate::quit::{has_unsaved_work_in, quitting_needs_the_page_to_ask};
use crate::plugin_helpers::PluginHelpers;
use crate::testing::app_state_on_an_engine;
use crate::where_saved::WhereSaved;
use crate::{AppState, made_new, plugin_tracks};

const RATE: u32 = 48_000;
const CASES: u32 = 256;
const STEPS_AT_MOST: usize = 20;
const SEED_FROM: &str = "SAW_LEAVING_SEED";
const FIRST_TEMPO: f64 = 60.0;
const SAVED_FIRST_AT: f64 = 120.0;
const SAVED_AGAIN_AT: f64 = 121.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum To {
    Open,
    New,
    Revert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    OutsideAppEdits,
    KnobTurned,
    WatcherLooks,
    Saved,
    Quit,
    Leaving { to: To, dont_save: bool },
    Chosen,
    ReadEnds,
}

#[derive(Clone, Copy)]
enum Meanwhile {
    OutsideAppEdits,
    KnobTurned,
    WatcherLooks,
}

impl Step {
    fn meanwhile(self) -> Option<Meanwhile> {
        match self {
            Step::OutsideAppEdits => Some(Meanwhile::OutsideAppEdits),
            Step::KnobTurned => Some(Meanwhile::KnobTurned),
            Step::WatcherLooks => Some(Meanwhile::WatcherLooks),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AtBug459 {
    KnobsInTheWindowsExcused,
    Reported,
}

#[derive(Debug)]
struct Failure {
    why: String,
    dropped: Changes,
    knobs: Changes,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (changes dropped: {:?}; of them turned in a plugin's window: {:?})", self.why, self.dropped, self.knobs.intersection(&self.dropped).collect::<Vec<_>>())
    }
}

enum Stop {
    Left,
    Quit,
    Failed(Failure),
}

fn swap_verdict(shell: Leaving, model: Option<Leaving>) -> Result<Leaving, &'static str> {
    match (shell, model) {
        (_, None) => Err("the shell swapped or refused a swap the model never reached"),
        (shell, Some(model)) if shell == model => Ok(shell),
        (Leaving::Left, Some(_)) => Err("the shell left the song where the model asks first"),
        (Leaving::AskFirst, Some(_)) => Err("the shell asked first where the model leaves"),
    }
}

fn settling_verdict(model: Option<Leaving>, read_began: bool) -> Result<(), &'static str> {
    match (model, read_began) {
        (Some(Leaving::Left), true) | (Some(Leaving::AskFirst), false) => Ok(()),
        (None, _) => Err("the shell checked as it settled where the model never settled"),
        (Some(Leaving::Left), false) => Err("the shell asked first as it settled where the model goes on"),
        (Some(Leaving::AskFirst), true) => Err("the shell went on past its check as it settled where the model asks first"),
    }
}

fn quit_verdict(shell_asks: bool, model: Leaving) -> Result<Leaving, &'static str> {
    match (shell_asks, model) {
        (false, Leaving::Left) => Ok(Leaving::Left),
        (true, Leaving::AskFirst) => Ok(Leaving::AskFirst),
        (false, Leaving::AskFirst) => Err("the shell quit without asking where the model asks first"),
        (true, Leaving::Left) => Err("the shell asked before quitting where nothing would be lost"),
    }
}

struct Folders {
    song: PathBuf,
    another: PathBuf,
    app_data: PathBuf,
}

fn a_song() -> Project {
    Project::empty_with_track_named("Synth", TimeSignature::new(4, 4))
}

fn launched(app_data: &Path, folder: Option<PathBuf>) -> AppState {
    let (state, _) = app_state_on_an_engine(Session::new(a_song()), RATE);
    state.safety_copies.keep_never_saved_songs_in(app_data.to_path_buf());
    *state.where_saved.lock().unwrap() = WhereSaved::from(folder);
    state
}

fn tempo_set(state: &AppState, bpm: f64) {
    state.session.lock().unwrap().edit(vec![Command::SetTempo { bpm }]).unwrap();
}

fn folders(test: &str) -> Folders {
    let scratch = saw_test_folders::scratch(&format!("leaving-never-drops-{test}"));
    std::fs::create_dir_all(&scratch).unwrap();
    let app_data = scratch.join("app data");
    let (song, another) = (scratch.join("Song.saw"), scratch.join("Another.saw"));
    let saving = launched(&app_data, None);
    tempo_set(&saving, SAVED_FIRST_AT);
    save_in(&saving, song.clone()).unwrap();
    tempo_set(&saving, SAVED_AGAIN_AT);
    save_in(&saving, song.clone()).unwrap();
    save_in(&launched(&app_data, None), another.clone()).unwrap();
    Folders { song, another, app_data }
}

fn tempo_of(change: Change) -> Command {
    Command::SetTempo { bpm: FIRST_TEMPO + f64::from(change) }
}

struct Case<'a> {
    state: AppState,
    windows: Sender<Command>,
    let_go: LetGo,
    folders: &'a Folders,
    at_bug_459: AtBug459,
    tempo_at_first: f64,
    steps: RefCell<VecDeque<Step>>,
    song: RefCell<Song>,
    last_change: Cell<Change>,
    knobs: RefCell<Changes>,
    excused: RefCell<Changes>,
    taken: RefCell<Vec<String>>,
    expected: Cell<Option<Leaving>>,
    checked_as_settled: Cell<Option<Leaving>>,
    let_go_at_the_swap: RefCell<Option<Changes>>,
    stopped: RefCell<Option<Stop>>,
}

impl<'a> Case<'a> {
    fn new(folders: &'a Folders, steps: &[Step], at_bug_459: AtBug459) -> Case<'a> {
        let state = launched(&folders.app_data, Some(folders.song.clone()));
        let (windows, turned) = mpsc::channel();
        *state.plugins.lock().unwrap() = PluginHelpers::with_edits_from_outside_the_helpers(plugin_tracks::live_helper_start(RATE), Box::new(move || turned.try_iter().collect()));
        let tempo_at_first = state.session.lock().unwrap().project().tempo_bpm();
        Case {
            state,
            windows,
            let_go: LetGo::default(),
            folders,
            at_bug_459,
            tempo_at_first,
            steps: RefCell::new(steps.iter().copied().collect()),
            song: RefCell::default(),
            last_change: Cell::new(0),
            knobs: RefCell::default(),
            excused: RefCell::default(),
            taken: RefCell::default(),
            expected: Cell::new(None),
            checked_as_settled: Cell::new(None),
            let_go_at_the_swap: RefCell::new(None),
            stopped: RefCell::new(None),
        }
    }

    fn next_step(&self) -> Option<Step> {
        let step = self.steps.borrow_mut().pop_front()?;
        self.taken.borrow_mut().push(format!("{step:?}"));
        Some(step)
    }

    fn told(&self, what: &str) {
        if let Some(last) = self.taken.borrow_mut().last_mut() {
            last.push_str(&format!(" [{what}]"));
        }
    }

    fn dropped(&self, let_go: Option<&Changes>) -> Changes {
        self.song.borrow().dropped_unasked(let_go).difference(&self.excused.borrow()).copied().collect()
    }

    fn failed(&self, why: impl Into<String>, let_go: Option<&Changes>) -> Stop {
        let dropped = self.song.borrow().dropped_unasked(let_go);
        Stop::Failed(Failure { why: format!("{} after {}", why.into(), self.taken.borrow().join(", ")), dropped, knobs: self.knobs.borrow().clone() })
    }

    fn model(&self, step: impl FnOnce(Song) -> Song) {
        let song = self.song.take();
        *self.song.borrow_mut() = step(song);
    }

    fn a_change(&self) -> Change {
        let change = self.last_change.get() + 1;
        self.last_change.set(change);
        self.told(&format!("change {change}"));
        change
    }

    fn stands_as_the_model_says(&self) -> Result<(), Stop> {
        let unsaved = has_unsaved_work_in(&self.state.session, &self.state.where_saved);
        let tempo = self.state.session.lock().unwrap().project().tempo_bpm();
        let song = self.song.borrow();
        let model_unsaved = !song.unsaved().is_empty();
        let model_tempo = song.latest_in_the_session().map_or(self.tempo_at_first, |change| FIRST_TEMPO + f64::from(change));
        drop(song);
        if unsaved != model_unsaved {
            return Err(self.failed(format!("the shell says unsaved is {unsaved} where the model says {model_unsaved}"), None));
        }
        if tempo != model_tempo {
            return Err(self.failed(format!("the session's tempo is {tempo} where the model's latest change makes it {model_tempo}"), None));
        }
        Ok(())
    }

    fn left_dropping_nothing(&self, stop: Stop, let_go: Option<&Changes>) -> Result<(), Stop> {
        if self.dropped(let_go).is_empty() { Err(stop) } else { Err(self.failed("the song was left with changes neither saved nor let go", let_go)) }
    }

    fn run(&self) -> Result<(), Stop> {
        while let Some(step) = self.next_step() {
            match step {
                Step::Saved => self.saved()?,
                Step::Quit => self.quit(None)?,
                Step::Leaving { to, dont_save } => self.leaving(to, dont_save)?,
                step => {
                    if let Some(meanwhile) = step.meanwhile() {
                        self.meanwhile(meanwhile)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn meanwhile(&self, step: Meanwhile) -> Result<(), Stop> {
        match step {
            Meanwhile::OutsideAppEdits => {
                let change = self.a_change();
                let edited = OpenProject::of(&self.state).change(|session| session.edit(vec![tempo_of(change)]), |edited, _| edited, |edited| edited);
                edited.expect("the session").expect("the edit");
                self.model(|song| song.changed_by_an_outside_app(change));
            }
            Meanwhile::KnobTurned => {
                let change = self.a_change();
                self.windows.send(tempo_of(change)).expect("the stand-in for the plugin windows");
                self.knobs.borrow_mut().insert(change);
                self.model(|song| song.knob_turned(change));
            }
            Meanwhile::WatcherLooks => {
                plugin_tracks::window_edits_looked_at(&self.state).expect("the watcher looks");
                self.model(Song::settled);
            }
        }
        self.stands_as_the_model_says()
    }

    fn saved(&self) -> Result<(), Stop> {
        save_in(&self.state, self.folders.song.clone()).expect("the song is saved");
        self.model(Song::saved);
        self.stands_as_the_model_says()
    }

    fn quit(&self, let_go_while_opening: Option<&Changes>) -> Result<(), Stop> {
        let asks = quitting_needs_the_page_to_ask(&self.state, &self.let_go, |_| {}, |_| {});
        self.model(Song::settled);
        let model = self.song.borrow().checked(let_go_while_opening);
        self.told(if asks { "asks" } else { "quits" });
        match quit_verdict(asks, model) {
            Ok(Leaving::Left) => self.left_dropping_nothing(Stop::Quit, let_go_while_opening),
            Ok(Leaving::AskFirst) => self.stands_as_the_model_says(),
            Err(why) => Err(self.failed(why, let_go_while_opening)),
        }
    }

    fn during(&self, ends_with: Step, let_go_while_opening: Option<&Changes>) -> Result<bool, Stop> {
        while let Some(step) = self.next_step() {
            if step == ends_with {
                return Ok(true);
            }
            if step == Step::Quit {
                self.quit(let_go_while_opening)?;
            } else if let Some(meanwhile) = step.meanwhile() {
                self.meanwhile(meanwhile)?;
            }
        }
        Ok(false)
    }

    fn stopped_or<T>(&self, outcome: Result<T, Stop>, otherwise: T) -> T {
        outcome.unwrap_or_else(|stop| {
            *self.stopped.borrow_mut() = Some(stop);
            otherwise
        })
    }

    fn stopped_inside(&self) -> Result<(), Stop> {
        self.stopped.take().map_or(Ok(()), Err)
    }

    fn settled_and_checked_by_the_model(&self, let_go: Option<&Changes>) {
        self.model(Song::settled);
        self.checked_as_settled.set(Some(self.song.borrow().checked(let_go)));
    }

    fn swap_expected(&self, let_go: Option<&Changes>) {
        let song = self.song.take();
        let excused = match self.at_bug_459 {
            AtBug459::KnobsInTheWindowsExcused => song.knobs_in_the_windows().clone(),
            AtBug459::Reported => Changes::new(),
        };
        let (song, leaving) = if excused.is_empty() {
            song.swapped(let_go)
        } else {
            let leaving = song.checked(let_go);
            (song, leaving)
        };
        *self.song.borrow_mut() = song;
        *self.excused.borrow_mut() = excused;
        self.expected.set(Some(leaving));
        *self.let_go_at_the_swap.borrow_mut() = let_go.cloned();
    }

    fn swapped(&self, shell: Leaving) -> Result<(), Stop> {
        let let_go = self.let_go_at_the_swap.borrow().clone();
        self.told(if shell == Leaving::Left { "left" } else { "asks first" });
        match swap_verdict(shell, self.expected.take()) {
            Ok(Leaving::Left) => self.left_dropping_nothing(Stop::Left, let_go.as_ref()),
            Ok(Leaving::AskFirst) => self.stands_as_the_model_says(),
            Err(why) => Err(self.failed(why, let_go.as_ref())),
        }
    }

    fn leaving(&self, to: To, dont_save: bool) -> Result<(), Stop> {
        settled_to_leave_showing(&self.state, |_| {}).expect("the page settles before leaving");
        self.model(Song::settled);
        match to {
            To::Open => self.opening(dont_save),
            To::New => self.making_new(dont_save),
            To::Revert => self.reverting(),
        }
    }

    fn read_then<T>(&self, let_go_while_opening: Option<&Changes>, let_go: Option<&Changes>, swap: impl FnOnce() -> Result<T, NotLeft>) -> Result<T, NotLeft> {
        match self.during(Step::ReadEnds, let_go_while_opening) {
            Err(stop) => {
                *self.stopped.borrow_mut() = Some(stop);
                return Err(NotLeft::Because("the case stopped".to_string()));
            }
            Ok(false) => self.told("the read ends"),
            Ok(true) => {}
        }
        self.swap_expected(let_go);
        swap()
    }

    fn opening(&self, dont_save: bool) -> Result<(), Stop> {
        let let_go = self.song.borrow().noted_as_let_go(dont_save);
        let read_began = Cell::new(false);
        let chosen = || {
            let chosen = self.stopped_or(self.during(Step::Chosen, None), false);
            if chosen {
                self.settled_and_checked_by_the_model(let_go.as_ref());
            }
            chosen.then(|| self.folders.another.clone())
        };
        let opened = self.let_go.opening_once_settled(&self.state, dont_save, chosen, |_| {}, |folder, leave| {
            read_began.set(true);
            self.read_then(let_go.as_ref(), let_go.as_ref(), || opened_choosing(&self.state, folder, |e| e.to_string(), |_: &_| false, leave, |_| {}).map(drop))
        });
        self.stopped_inside()?;
        let Some((_, opened)) = opened else { return Ok(()) };
        self.ended_like(opened, let_go.as_ref(), read_began.get())
    }

    fn making_new(&self, dont_save: bool) -> Result<(), Stop> {
        self.let_go.note_before_the_new_dialog(&self.state, dont_save);
        let let_go = self.song.borrow().noted_as_let_go(dont_save);
        if !self.during(Step::Chosen, None)? {
            return Ok(());
        }
        self.settled_and_checked_by_the_model(let_go.as_ref());
        let read_began = Cell::new(false);
        let made = self.let_go.making_new_once_settled(&self.state, |_| {}, |leave| {
            read_began.set(true);
            self.read_then(None, let_go.as_ref(), || made_new(&self.state, a_song(), leave).map(drop))
        });
        self.stopped_inside()?;
        self.ended_like(made, let_go.as_ref(), read_began.get())
    }

    fn ended_like(&self, ended: Result<(), NotLeft>, let_go: Option<&Changes>, read_began: bool) -> Result<(), Stop> {
        if let Err(why) = settling_verdict(self.checked_as_settled.take(), read_began) {
            return Err(self.failed(why, let_go));
        }
        match (ended, read_began) {
            (Err(NotLeft::AskFirst), false) => {
                self.told("asks first as it settles");
                self.stands_as_the_model_says()
            }
            (Ok(()), true) => self.swapped(Leaving::Left),
            (Err(NotLeft::AskFirst), true) => self.swapped(Leaving::AskFirst),
            (Ok(()), false) => Err(self.failed("the shell left without its check as it settled", let_go)),
            (Err(NotLeft::Because(why)), _) => Err(self.failed(format!("the shell could not leave: {why}"), let_go)),
        }
    }

    fn reverting(&self) -> Result<(), Stop> {
        let ask = |asked: &RevertAsked| {
            let alert = self.song.borrow().asked_in_its_own_alert();
            let asking = match self.expected.take().map(|model| swap_verdict(Leaving::AskFirst, Some(model))) {
                Some(Err(why)) => Err(self.failed(why, self.let_go_at_the_swap.borrow().as_ref())),
                _ if asked.unsaved != alert.is_some() => Err(self.failed(format!("Revert's alert says unsaved is {} where the model says {}", asked.unsaved, alert.is_some()), None)),
                _ => self.during(Step::Chosen, None).inspect(|&pressed| {
                    if pressed {
                        self.swap_expected(alert.as_ref());
                    }
                }),
            };
            self.stopped_or(asking, false)
        };
        let backup = disk::backups(&self.folders.song).first().cloned().expect("a backup of the song");
        let reverted = reverted(&self.state, &self.folders.song, &backup, ask, |_| {}).expect("the backup is read");
        self.stopped_inside()?;
        match reverted {
            Some(_) => self.swapped(Leaving::Left),
            None => Ok(()),
        }
    }
}

fn ran(folders: &Folders, steps: &[Step], at_bug_459: AtBug459) -> Result<(), Failure> {
    let case = Case::new(folders, steps, at_bug_459);
    match case.run() {
        Ok(()) | Err(Stop::Left | Stop::Quit) => Ok(()),
        Err(Stop::Failed(failure)) => Err(failure),
    }
}

const EVERY_WAY_TO_LEAVE: &[To] = &[To::Open, To::New, To::Revert];
const OPEN_OR_NEW: &[To] = &[To::Open, To::New];

fn steps(ways_to_leave: &'static [To]) -> impl Strategy<Value = Vec<Step>> {
    let to = proptest::sample::select(ways_to_leave);
    let step = prop_oneof![
        3 => Just(Step::OutsideAppEdits),
        3 => Just(Step::KnobTurned),
        2 => Just(Step::WatcherLooks),
        1 => Just(Step::Saved),
        1 => Just(Step::Quit),
        4 => (to, any::<bool>()).prop_map(|(to, dont_save)| Step::Leaving { to, dont_save }),
        4 => Just(Step::Chosen),
        3 => Just(Step::ReadEnds),
    ];
    proptest::collection::vec(step, 1..=STEPS_AT_MOST)
}

fn the_seed() -> u64 {
    std::env::var(SEED_FROM).ok().and_then(|seed| seed.parse().ok()).unwrap_or_else(|| RandomState::new().hash_one(Instant::now()))
}

fn runner(seed: u64) -> TestRunner {
    let mut bytes = [0; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    let config = Config { cases: CASES, failure_persistence: None, ..Config::default() };
    TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &bytes))
}

type Found = Result<(), TestError<Vec<Step>>>;

fn searched(folders: &Folders, seed: u64, ways_to_leave: &'static [To], at_bug_459: AtBug459) -> Found {
    runner(seed).run(&steps(ways_to_leave), |steps| ran(folders, &steps, at_bug_459).map_err(|failure| TestCaseError::fail(failure.to_string())))
}

fn repeat_with(seed: u64) -> String {
    format!("{SEED_FROM}={seed}")
}

#[test]
fn leaving_a_song_drops_nothing_nobody_was_asked_about() {
    let folders = folders("drops-nothing");
    let seed = the_seed();

    if let Err(found) = searched(&folders, seed, EVERY_WAY_TO_LEAVE, AtBug459::KnobsInTheWindowsExcused) {
        panic!("{found}\nrepeat it with {}", repeat_with(seed));
    }
}

fn bug_459_found(folders: &Folders, seed: u64, ways_to_leave: &'static [To]) -> (Vec<Step>, Failure) {
    let Err(TestError::Fail(_, shortest)) = searched(folders, seed, ways_to_leave, AtBug459::Reported) else {
        panic!("leaving by {ways_to_leave:?}, no sequence dropped a knob turn: has bug 459 been fixed? ({})", repeat_with(seed));
    };
    let failure = ran(folders, &shortest, AtBug459::Reported).expect_err("the shortest sequence fails again");
    println!("bug 459, leaving by {ways_to_leave:?}, found with {}: {shortest:?}\n{failure}", repeat_with(seed));
    (shortest, failure)
}

fn left_by(steps: &[Step]) -> Vec<To> {
    steps.iter().filter_map(|step| if let Step::Leaving { to, .. } = step { Some(*to) } else { None }).collect()
}

#[test]
fn known_bug_459_a_knob_turned_after_the_check_is_dropped_at_the_swap() {
    let folders = folders("bug-459");
    let seed = the_seed();

    for ways_to_leave in [EVERY_WAY_TO_LEAVE, OPEN_OR_NEW] {
        let (shortest, failure) = bug_459_found(&folders, seed, ways_to_leave);

        assert!(!failure.dropped.is_empty(), "{failure}");
        assert!(failure.dropped.is_subset(&failure.knobs), "{failure}");
        assert!(left_by(&shortest).iter().all(|to| ways_to_leave.contains(to)), "{shortest:?}");
    }
}
