use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::time::Instant;

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestError, TestRng, TestRunner};
use saw_core::{Command, Project, Session, TimeSignature};
use saw_disk as disk;
use saw_mcp::OpenSession;

use super::{opened_choosing, reverted, save_in};
use crate::backups::RevertAsked;
use crate::leaving::{Wait, settled_before_leaving};
use crate::let_go::reference::{Change, Changes, Leaving, Song};
use crate::let_go::{LetGo, NotLeft};
use crate::outside_apps::OpenProject;
use crate::quit::{has_unsaved_work_in, unsaved_once_the_take_is_kept, unsaved_work_never_let_go};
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum AtBug459 {
    StopTheCase,
    RunOn,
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
    AtBug459,
    Failed(Failure),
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
    let_go: LetGo,
    folders: &'a Folders,
    at_bug_459: AtBug459,
    steps: RefCell<VecDeque<Step>>,
    song: RefCell<Song>,
    last_change: Cell<Change>,
    knobs: RefCell<Changes>,
    taken: RefCell<Vec<String>>,
    expected: Cell<Option<Leaving>>,
    checked_as_settled: Cell<Option<Leaving>>,
    let_go_at_the_swap: RefCell<Option<Changes>>,
    stopped: RefCell<Option<Stop>>,
}

impl<'a> Case<'a> {
    fn new(folders: &'a Folders, steps: &[Step], at_bug_459: AtBug459) -> Case<'a> {
        Case {
            state: launched(&folders.app_data, Some(folders.song.clone())),
            let_go: LetGo::default(),
            folders,
            at_bug_459,
            steps: RefCell::new(steps.iter().copied().collect()),
            song: RefCell::default(),
            last_change: Cell::new(0),
            knobs: RefCell::default(),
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

    fn unsaved_as_the_model_says(&self) -> Result<(), Stop> {
        let shell = has_unsaved_work_in(&self.state.session, &self.state.where_saved);
        let model = !self.song.borrow().unsaved().is_empty();
        if shell == model { Ok(()) } else { Err(self.failed(format!("the shell says unsaved is {shell} where the model says {model}"), None)) }
    }

    fn run(&self) -> Result<(), Stop> {
        while let Some(step) = self.next_step() {
            match step {
                Step::OutsideAppEdits | Step::KnobTurned | Step::WatcherLooks => self.meanwhile(step)?,
                Step::Saved => self.saved()?,
                Step::Quit => self.quit(None)?,
                Step::Leaving { to, dont_save } => self.leaving(to, dont_save)?,
                Step::Chosen | Step::ReadEnds => {}
            }
        }
        Ok(())
    }

    fn meanwhile(&self, step: Step) -> Result<(), Stop> {
        match step {
            Step::OutsideAppEdits => {
                let change = self.a_change();
                let edited = OpenProject::of(&self.state).change(|session| session.edit(vec![tempo_of(change)]), |edited, _| edited, |edited| edited);
                edited.expect("the session").expect("the edit");
                self.model(|song| song.changed_by_an_outside_app(change));
            }
            Step::KnobTurned => {
                let change = self.a_change();
                self.state.plugins.lock().unwrap().fake_windows.turned(tempo_of(change));
                self.knobs.borrow_mut().insert(change);
                self.model(|song| song.knob_turned(change));
            }
            Step::WatcherLooks => {
                plugin_tracks::window_edits_looked_at(&self.state).expect("the watcher looks");
                self.model(Song::settled);
            }
            _ => return Ok(()),
        }
        self.unsaved_as_the_model_says()
    }

    fn saved(&self) -> Result<(), Stop> {
        save_in(&self.state, self.folders.song.clone()).expect("the song is saved");
        self.model(Song::saved);
        self.unsaved_as_the_model_says()
    }

    fn quit(&self, let_go_while_opening: Option<&Changes>) -> Result<(), Stop> {
        plugin_tracks::settled_in(&self.state).expect("the windows settle");
        let unsaved = unsaved_once_the_take_is_kept(&self.state, || Wait::GiveUp, |_| {});
        let quits = !(unsaved && unsaved_work_never_let_go(&self.state, &self.let_go));
        self.model(Song::settled);
        let model_quits = self.song.borrow().checked(let_go_while_opening) == Leaving::Left;
        self.told(if quits { "quits" } else { "asks" });
        match (quits, model_quits) {
            (true, true) => Err(Stop::Quit),
            (false, false) => Ok(()),
            (true, false) => Err(self.failed("the shell quit without asking", let_go_while_opening)),
            (false, true) => Err(self.failed("the shell asked before quitting where nothing would be lost", let_go_while_opening)),
        }
    }

    fn during(&self, ends_with: Step, let_go_while_opening: Option<&Changes>) -> Result<bool, Stop> {
        while let Some(step) = self.next_step() {
            match step {
                ending if ending == ends_with => return Ok(true),
                Step::OutsideAppEdits | Step::KnobTurned | Step::WatcherLooks => self.meanwhile(step)?,
                Step::Quit => self.quit(let_go_while_opening)?,
                _ => {}
            }
        }
        Ok(false)
    }

    fn kept<T>(&self, outcome: Result<T, Stop>, otherwise: T) -> T {
        outcome.unwrap_or_else(|stop| {
            *self.stopped.borrow_mut() = Some(stop);
            otherwise
        })
    }

    fn stopped_inside(&self) -> Result<(), Stop> {
        self.stopped.take().map_or(Ok(()), Err)
    }

    fn settled_by_the_shell(&self, let_go: Option<&Changes>) -> Result<(), String> {
        settled_before_leaving(&self.state, || Wait::GiveUp, |_| {})?;
        self.model(Song::settled);
        self.checked_as_settled.set(Some(self.song.borrow().checked(let_go)));
        Ok(())
    }

    fn swap_expected(&self, let_go: Option<&Changes>) -> Result<(), Stop> {
        if self.at_bug_459 == AtBug459::StopTheCase && !self.song.borrow().knobs_in_the_windows().is_empty() {
            return Err(Stop::AtBug459);
        }
        let (song, leaving) = self.song.take().swapped(let_go);
        *self.song.borrow_mut() = song;
        self.expected.set(Some(leaving));
        *self.let_go_at_the_swap.borrow_mut() = let_go.cloned();
        Ok(())
    }

    fn swapped(&self, shell: Leaving) -> Result<(), Stop> {
        let let_go = self.let_go_at_the_swap.borrow().clone();
        self.told(if shell == Leaving::Left { "left" } else { "asks first" });
        match (shell, self.expected.take()) {
            (Leaving::Left, Some(Leaving::Left)) => Err(Stop::Left),
            (Leaving::AskFirst, Some(Leaving::AskFirst)) => self.unsaved_as_the_model_says(),
            (Leaving::Left, _) => Err(self.failed("the shell left the song where the model asks first", let_go.as_ref())),
            (Leaving::AskFirst, _) => Err(self.failed("the shell asked first where the model leaves", let_go.as_ref())),
        }
    }

    fn checked_at_settling(&self, let_go: Option<&Changes>, read_began: bool) -> Result<(), Stop> {
        match (self.checked_as_settled.take(), read_began) {
            (Some(Leaving::Left), true) | (Some(Leaving::AskFirst), false) => Ok(()),
            (None, _) => Err(self.failed("the shell did not settle before leaving", let_go)),
            (Some(Leaving::Left), false) => Err(self.failed("the shell asked first as it settled where the model goes on", let_go)),
            (Some(Leaving::AskFirst), true) => Err(self.failed("the shell went on past its check as it settled where the model asks first", let_go)),
        }
    }

    fn leaving(&self, to: To, dont_save: bool) -> Result<(), Stop> {
        settled_before_leaving(&self.state, || Wait::GiveUp, |_| {}).expect("the page settles before leaving");
        self.model(Song::settled);
        match to {
            To::Open => self.opening(dont_save),
            To::New => self.making_new(dont_save),
            To::Revert => self.reverting(),
        }
    }

    fn read_then<T>(&self, let_go_while_opening: Option<&Changes>, let_go: Option<&Changes>, swap: impl FnOnce() -> Result<T, NotLeft>) -> Result<T, NotLeft> {
        let ready = self.during(Step::ReadEnds, let_go_while_opening).and_then(|_| self.swap_expected(let_go));
        if !self.kept(ready.map(|()| true), false) {
            return Err(NotLeft::Because("the case stopped".to_string()));
        }
        swap()
    }

    fn opening(&self, dont_save: bool) -> Result<(), Stop> {
        let let_go = self.song.borrow().noted_as_let_go(dont_save);
        let read_began = Cell::new(false);
        let opened = self.let_go.through_an_open(
            &self.state,
            dont_save,
            || self.kept(self.during(Step::Chosen, None), false).then(|| self.folders.another.clone()),
            || self.settled_by_the_shell(let_go.as_ref()),
            |folder, let_go_by_the_page| {
                read_began.set(true);
                self.read_then(let_go.as_ref(), let_go.as_ref(), || {
                    opened_choosing(&self.state, folder, |e| e.to_string(), |_: &_| false, |standing| let_go_by_the_page.or_ask_first(standing), |_| {}).map(drop)
                })
            },
        );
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
        let read_began = Cell::new(false);
        let made = self.let_go.through_a_new(
            &self.state,
            || self.settled_by_the_shell(let_go.as_ref()),
            |let_go_by_the_page| {
                read_began.set(true);
                self.read_then(None, let_go.as_ref(), || made_new(&self.state, a_song(), |standing| let_go_by_the_page.or_ask_first(standing)).map(drop))
            },
        );
        self.stopped_inside()?;
        self.ended_like(made, let_go.as_ref(), read_began.get())
    }

    fn ended_like(&self, ended: Result<(), NotLeft>, let_go: Option<&Changes>, read_began: bool) -> Result<(), Stop> {
        if !read_began {
            self.checked_at_settling(let_go, false)?;
            return match ended {
                Err(NotLeft::AskFirst) => {
                    self.told("asks first as it settles");
                    self.unsaved_as_the_model_says()
                }
                Ok(()) => Err(self.failed("the shell left without its check as it settled", let_go)),
                Err(NotLeft::Because(why)) => Err(self.failed(format!("the shell could not leave: {why}"), let_go)),
            };
        }
        self.checked_at_settling(let_go, true)?;
        match ended {
            Ok(()) => self.swapped(Leaving::Left),
            Err(NotLeft::AskFirst) => self.swapped(Leaving::AskFirst),
            Err(NotLeft::Because(why)) => Err(self.failed(format!("the shell could not leave: {why}"), let_go)),
        }
    }

    fn reverting(&self) -> Result<(), Stop> {
        let ask = |asked: &RevertAsked| {
            let again = self.expected.take();
            let alert = self.song.borrow().asked_in_its_own_alert();
            let asking = match again {
                Some(Leaving::Left) => Err(self.failed("the shell asked again where the model leaves", self.let_go_at_the_swap.borrow().as_ref())),
                _ if asked.unsaved != alert.is_some() => Err(self.failed(format!("Revert's alert says unsaved is {} where the model says {}", asked.unsaved, alert.is_some()), None)),
                _ => self.during(Step::Chosen, None).and_then(|pressed| if pressed { self.swap_expected(alert.as_ref()).map(|()| true) } else { Ok(false) }),
            };
            self.kept(asking, false)
        };
        let backup = disk::backups(&self.folders.song).pop().expect("a backup of the song");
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
        Ok(()) | Err(Stop::Left | Stop::Quit | Stop::AtBug459) => Ok(()),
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

    if let Err(found) = searched(&folders, seed, EVERY_WAY_TO_LEAVE, AtBug459::StopTheCase) {
        panic!("{found}\nrepeat it with {}", repeat_with(seed));
    }
}

fn bug_459_found(folders: &Folders, seed: u64, ways_to_leave: &'static [To]) -> (Vec<Step>, Failure) {
    let Err(TestError::Fail(_, shortest)) = searched(folders, seed, ways_to_leave, AtBug459::RunOn) else {
        panic!("leaving by {ways_to_leave:?}, no sequence dropped a knob turn: has bug 459 been fixed? ({})", repeat_with(seed));
    };
    let failure = ran(folders, &shortest, AtBug459::RunOn).expect_err("the shortest sequence fails again");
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
