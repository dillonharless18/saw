use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, RandomState};
use std::time::Instant;

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestError, TestRng, TestRunner};
use saw_core::PluginRef;
use saw_plugin_host::{Edited, Reply};

use super::{Answered, Edits, HelperLife, Hearing, Latency, Look, Restate, Restating, Stage, Taken, hearing_once_back};

const SEED_FROM: &str = "SAW_HELPER_LIFE_SEED";
const CASES: u32 = 1024;
const STEPS_AT_MOST: usize = 30;
const LATENCY: Latency = 64;
const PLUGIN: &str = "fake:quieter";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    KnobTurned,
    WatcherLooks,
    ChangedUnheard,
    WindowOpened,
    SetAsked,
    CurveLetGo,
    LoanBack { reports_as_before: bool },
    StateGiven,
    Swapped { same_state: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Here,
    Away,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LentFor {
    Window,
    Set,
    GiveBack,
    Restate { song: u8, given: bool },
}

#[derive(Debug, Clone, Copy)]
struct Loan {
    ticket: u64,
    process: u32,
    lent_for: LentFor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Made {
    on: u8,
    holding: u8,
}

#[derive(Default)]
struct Model {
    made: BTreeMap<u16, Made>,
    delivered: BTreeMap<u16, u8>,
    overtaken: BTreeSet<u16>,
    dropped_at_a_restart: BTreeSet<u16>,
}

impl Model {
    fn owed_to(&self, song: u8) -> Vec<u16> {
        self.made
            .iter()
            .filter(|(turn, made)| made.on == song && made.holding == song && !self.overtaken.contains(turn) && !self.dropped_at_a_restart.contains(turn) && !self.delivered.contains_key(turn))
            .map(|(turn, _)| *turn)
            .collect()
    }
}

fn song_state(song: u8) -> PluginRef {
    PluginRef { id: PLUGIN.to_string(), state: vec![song, 0, 0] }
}

fn edited(holding: u8, turn: u16) -> Edited {
    let [high, low] = turn.to_be_bytes();
    Edited { state: vec![holding, high, low], latency_frames: LATENCY, tail_frames: 0 }
}

fn turn_of(state: &[u8]) -> Option<(u8, u16)> {
    match state {
        [holding, high, low] if [*high, *low] != [0, 0] => Some((*holding, u16::from_be_bytes([*high, *low]))),
        _ => None,
    }
}

struct Case {
    life: HelperLife<Latency>,
    held: Held,
    channel: Vec<Edited>,
    process: u32,
    plugin_holds: u8,
    unheard: bool,
    window_open: bool,
    song: u8,
    loans: Vec<Loan>,
    tickets: u64,
    turns: u16,
    model: Model,
}

impl Case {
    fn new() -> Case {
        Case {
            life: HelperLife::new(song_state(1), Stage::Running { reported: LATENCY }),
            held: Held::Here,
            channel: Vec::new(),
            process: 0,
            plugin_holds: 1,
            unheard: false,
            window_open: false,
            song: 1,
            loans: Vec::new(),
            tickets: 0,
            turns: 0,
            model: Model::default(),
        }
    }

    fn heard(&mut self, hearing: Hearing) -> Vec<Edited> {
        match (hearing, self.held) {
            (Hearing::TheHelper, Held::Here) | (Hearing::TheLoan, Held::Away) => std::mem::take(&mut self.channel),
            (Hearing::TheLoanOnceItsStateIsGiven, Held::Away) if self.restate_given_and_out() => std::mem::take(&mut self.channel),
            _ => Vec::new(),
        }
    }

    fn delivered(&mut self, edits: &Edits, to: u8) -> Result<(), String> {
        for plugin in &edits.plugins {
            self.delivered_one(plugin, to)?;
        }
        Ok(())
    }

    fn delivered_one(&mut self, plugin: &PluginRef, to: u8) -> Result<(), String> {
        let Some((holding, turn)) = turn_of(&plugin.state) else { return Err(format!("an edit that no turn made reached song {to}: {:?}", plugin.state)) };
        if holding != to {
            return Err(format!("turn {turn}, made on song {holding}'s state, landed on song {to}"));
        }
        if self.model.delivered.insert(turn, to).is_some() {
            return Err(format!("turn {turn} reached song {to} twice"));
        }
        Ok(())
    }

    fn next_ticket(&mut self) -> u64 {
        self.tickets += 1;
        self.tickets
    }

    fn next_turn(&mut self) -> u16 {
        self.turns += 1;
        self.turns
    }

    fn lent(&mut self, restating: Option<PluginRef>, lent_for: LentFor) -> bool {
        let ticket = self.next_ticket();
        if self.life.lent(ticket, restating).is_err() {
            return false;
        }
        self.held = Held::Away;
        self.loans.push(Loan { ticket, process: self.process, lent_for });
        true
    }

    fn restate_given_and_out(&self) -> bool {
        self.loans.iter().any(|loan| loan.process == self.process && matches!(loan.lent_for, LentFor::Restate { given: true, .. }))
    }

    fn knob_turned(&mut self) {
        if !self.window_open {
            return;
        }
        let turn = self.next_turn();
        self.unheard = false;
        self.channel.push(edited(self.plugin_holds, turn));
        self.model.made.insert(turn, Made { on: self.song, holding: self.plugin_holds });
    }

    fn watcher_looks(&mut self) -> Result<(), String> {
        let heard = self.heard(self.life.hears(Look::ByTheWatcher));
        let edits = self.life.edits_heard(Look::ByTheWatcher, heard);
        self.delivered(&edits, self.song)
    }

    fn window_opened(&mut self) {
        if self.lent(None, LentFor::Window) {
            self.life.opened_its_window();
            self.window_open = true;
        }
    }

    fn changed_unheard(&mut self) {
        self.unheard |= self.window_open;
    }

    fn set_asked(&mut self) {
        let _refused_when_busy = self.lent(None, LentFor::Set);
    }

    fn curve_let_go(&mut self) {
        let _refused_when_busy = self.lent(None, LentFor::GiveBack);
    }

    fn overtaken(&mut self) {
        for edit in std::mem::take(&mut self.channel) {
            if let Some((_, turn)) = turn_of(&edit.state) {
                self.model.overtaken.insert(turn);
            }
        }
    }

    fn state_given(&mut self) {
        let alive = self.process;
        let Some(loan) = self.loans.iter_mut().find(|loan| loan.process == alive && matches!(loan.lent_for, LentFor::Restate { given: false, .. })) else { return };
        let LentFor::Restate { song, .. } = loan.lent_for else { return };
        loan.lent_for = LentFor::Restate { song, given: true };
        self.given(song);
    }

    fn given(&mut self, song: u8) {
        self.overtaken();
        self.plugin_holds = song;
        self.unheard = false;
    }

    fn loan_back(&mut self, reports_as_before: bool) -> Result<(), String> {
        if self.loans.is_empty() {
            return Ok(());
        }
        let loan = self.loans.remove(0);
        if loan.process != self.process {
            return match self.life.back(loan.ticket, Answered::Nothing, Vec::new()) {
                Taken::Nothing => Ok(()),
                taken => Err(format!("a loan of a stopped helper came back to {taken:?}")),
            };
        }
        match loan.lent_for {
            LentFor::Restate { song, given: false } => self.given(song),
            LentFor::GiveBack => self.given(self.song),
            LentFor::Window | LentFor::Set | LentFor::Restate { given: true, .. } => {}
        }
        let report = Ok(Reply::Report { latency_frames: if reports_as_before { LATENCY } else { LATENCY + 1 }, tail_frames: 0 });
        let answered = match loan.lent_for {
            LentFor::Window => Answered::Nothing,
            LentFor::Set => Answered::Set(Ok(edited(self.plugin_holds, self.next_turn()))),
            LentFor::GiveBack => Answered::StateGivenBack(report),
            LentFor::Restate { .. } => Answered::Restated(report),
        };
        if !self.life.lent_as(loan.ticket) {
            return Err(format!("the helper's own loan {} was not taken back", loan.ticket));
        }
        self.held = Held::Here;
        let heard = self.heard(hearing_once_back(&answered));
        match self.life.back(loan.ticket, answered, heard) {
            Taken::Set(Ok(set)) => {
                self.delivered(&set.edits, self.song)?;
                let (holding, turn) = turn_of(&set.set.state).ok_or("a set made no change")?;
                self.model.made.insert(turn, Made { on: self.song, holding });
                self.delivered_one(&set.set, self.song)
            }
            Taken::Restated(Restating::Refused) => {
                self.dropped_by_known_bug_722();
                self.restarted(self.song);
                Ok(())
            }
            Taken::Nothing | Taken::Restated(_) => Ok(()),
            Taken::Set(Err(error)) => Err(format!("a set was refused: {error}")),
        }
    }

    fn dropped_by_known_bug_722(&mut self) {
        let unheard: Vec<u16> = self.channel.iter().filter_map(|edit| turn_of(&edit.state)).map(|(_, turn)| turn).collect();
        self.model.dropped_at_a_restart.extend(unheard);
    }

    fn restarted(&mut self, song: u8) {
        self.life = HelperLife::new(song_state(song), Stage::Running { reported: LATENCY });
        self.held = Held::Here;
        self.channel.clear();
        self.process += 1;
        self.plugin_holds = song;
        self.unheard = false;
        self.window_open = false;
    }

    fn swapped(&mut self, same_state: bool) -> Result<(), String> {
        let left = self.song;
        let heard = self.heard(self.life.hears(Look::BeforeAnotherSong));
        let edits = self.life.edits_heard(Look::BeforeAnotherSong, heard);
        self.delivered(&edits, left)?;
        let dropped = self.model.owed_to(left);
        if !dropped.is_empty() {
            return Err(format!("leaving song {left} dropped turns {dropped:?}"));
        }
        self.song += 1;
        if self.life.is_lent() {
            self.restarted(self.song);
            return Ok(());
        }
        self.life.left_for_another_song();
        let wanted = if same_state { PluginRef { id: PLUGIN.to_string(), state: self.life.plugin.state.clone() } } else { song_state(self.song) };
        match self.life.asked_to_restate(&wanted) {
            Restate::Lend if self.lent(Some(wanted), LentFor::Restate { song: self.song, given: false }) => Ok(()),
            Restate::NothingToGive if same_state && self.unheard => Err(format!("song {} opened with a change its plugin made on song {left} and never told of", self.song)),
            Restate::NothingToGive if same_state => {
                self.plugin_holds = self.song;
                Ok(())
            }
            restate => Err(format!("a running helper was asked for a new song's state and answered {restate:?}")),
        }
    }

    fn ran(&mut self, step: Step) -> Result<(), String> {
        match step {
            Step::KnobTurned => {
                self.knob_turned();
                Ok(())
            }
            Step::WatcherLooks => self.watcher_looks(),
            Step::WindowOpened => {
                self.window_opened();
                Ok(())
            }
            Step::ChangedUnheard => {
                self.changed_unheard();
                Ok(())
            }
            Step::SetAsked => {
                self.set_asked();
                Ok(())
            }
            Step::CurveLetGo => {
                self.curve_let_go();
                Ok(())
            }
            Step::LoanBack { reports_as_before } => self.loan_back(reports_as_before),
            Step::StateGiven => {
                self.state_given();
                Ok(())
            }
            Step::Swapped { same_state } => self.swapped(same_state),
        }
    }
}

fn ran(steps: &[Step]) -> Result<(), String> {
    let mut case = Case::new();
    for (at, step) in steps.iter().enumerate() {
        case.ran(*step).map_err(|why| format!("after step {at} ({step:?}): {why}"))?;
    }
    Ok(())
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        5 => Just(Step::KnobTurned),
        3 => Just(Step::WatcherLooks),
        1 => Just(Step::ChangedUnheard),
        3 => Just(Step::WindowOpened),
        2 => Just(Step::SetAsked),
        1 => Just(Step::CurveLetGo),
        4 => prop_oneof![5 => Just(true), 1 => Just(false)].prop_map(|reports_as_before| Step::LoanBack { reports_as_before }),
        2 => Just(Step::StateGiven),
        3 => any::<bool>().prop_map(|same_state| Step::Swapped { same_state }),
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

fn searched(seed: u64) -> Result<(), TestError<Vec<Step>>> {
    runner(seed).run(&steps(), |steps| ran(&steps).map_err(TestCaseError::fail))
}

#[test]
fn every_turn_reaches_the_song_whose_state_it_was_made_on_and_none_is_dropped_unasked() {
    let seed = the_seed();
    if let Err(found) = searched(seed) {
        panic!("{found}\nrepeat it with {SEED_FROM}={seed}");
    }
}

#[test]
fn the_model_catches_a_turn_dropped_at_a_swap() {
    let mut case = Case::new();
    for step in [Step::WindowOpened, Step::LoanBack { reports_as_before: true }, Step::KnobTurned] {
        assert_eq!(case.ran(step), Ok(()));
    }
    let _the_turn_never_reaches_the_life = std::mem::take(&mut case.channel);
    assert_eq!(case.ran(Step::Swapped { same_state: false }), Err("leaving song 1 dropped turns [1]".to_string()));
}

#[test]
fn a_turn_made_after_a_restates_reply_and_before_its_loan_is_back_reaches_its_song_at_a_swap() {
    let mut case = Case::new();
    for step in [Step::WindowOpened, Step::LoanBack { reports_as_before: true }, Step::Swapped { same_state: false }, Step::StateGiven, Step::KnobTurned] {
        assert_eq!(case.ran(step), Ok(()));
    }
    assert_eq!(case.model.made.get(&1), Some(&Made { on: 2, holding: 2 }));
    assert_eq!(case.ran(Step::Swapped { same_state: false }), Ok(()));
    assert_eq!(case.model.delivered.get(&1), Some(&2));
}

#[test]
fn a_turn_made_while_a_restates_state_is_on_its_way_is_overtaken_and_never_heard_at_a_swap() {
    let mut case = Case::new();
    for step in [Step::WindowOpened, Step::LoanBack { reports_as_before: true }, Step::Swapped { same_state: false }, Step::KnobTurned] {
        assert_eq!(case.ran(step), Ok(()));
    }
    assert_eq!(case.ran(Step::Swapped { same_state: false }), Ok(()));
    assert!(!case.model.delivered.contains_key(&1));
}

#[test]
fn known_bug_722_a_turn_still_unheard_when_its_helper_restarts_is_dropped() {
    let mut case = Case::new();
    for step in [Step::WindowOpened, Step::LoanBack { reports_as_before: true }, Step::Swapped { same_state: false }, Step::StateGiven, Step::KnobTurned, Step::LoanBack { reports_as_before: false }] {
        assert_eq!(case.ran(step), Ok(()));
    }
    assert_eq!(case.model.dropped_at_a_restart, BTreeSet::from([1]));
    assert_eq!(case.ran(Step::Swapped { same_state: false }), Ok(()));
    assert!(!case.model.delivered.contains_key(&1));
}
