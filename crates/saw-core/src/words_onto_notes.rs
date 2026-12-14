use crate::syllables::Syllable;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedNote {
    pub onset_ms: f64,
    pub length_ms: f64,
}

impl TimedNote {
    fn end_ms(&self) -> f64 {
        self.onset_ms + self.length_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Span { syllable: usize, first_note: usize, notes: usize },
    Share { first_syllable: usize, note: usize, syllables: usize },
}

pub const HELD_ON: &str = "-";

const PHRASE_GAP_MS: f64 = 400.0;
const LEGATO_GAP_MS: f64 = 40.0;
const SHORT_NOTE_MS: f64 = 250.0;
const MOST_NOTES_A_SYLLABLE_SPANS: usize = 4;
const MOST_SYLLABLES_A_NOTE_SHARES: usize = 3;
const JOIN_ACROSS_A_PHRASE: f64 = 6.0;
const JOIN_LEGATO_SHORT: f64 = 0.2;
const JOIN_LEGATO: f64 = 0.7;
const JOIN_SHORT: f64 = 0.8;
const JOIN_DETACHED: f64 = 1.6;
const SHARE_WEIGHT: f64 = 1.2;
const LEAST_SHARE: f64 = 0.2;
const LONG_ENOUGH_TO_SHARE: f64 = 2.0;
const NOTE_LEFT_UNSUNG: f64 = 2.0;
const OFF_PHRASE: f64 = 2.0;
const LINE_ENDING_INSIDE_A_SHARE: f64 = 4.0;
const WORDS_LEFT_MID_LINE: f64 = 2.0;

struct Costs<'a> {
    notes: &'a [TimedNote],
    syllables: &'a [Syllable],
    typical_ms: f64,
    by_lines: bool,
}

impl Costs<'_> {
    fn gap_after(&self, note: usize) -> f64 {
        self.notes.get(note + 1).map_or(f64::INFINITY, |next| next.onset_ms - self.notes[note].end_ms())
    }

    fn join(&self, a: usize) -> f64 {
        let gap = self.gap_after(a);
        if gap > PHRASE_GAP_MS {
            return JOIN_ACROSS_A_PHRASE;
        }
        let legato = gap < LEGATO_GAP_MS;
        let short = self.notes[a].length_ms.min(self.notes[a + 1].length_ms) < SHORT_NOTE_MS;
        match (legato, short) {
            (true, true) => JOIN_LEGATO_SHORT,
            (true, false) => JOIN_LEGATO,
            (false, true) => JOIN_SHORT,
            (false, false) => JOIN_DETACHED,
        }
    }

    fn share(&self, note: usize) -> f64 {
        SHARE_WEIGHT * (LONG_ENOUGH_TO_SHARE - self.notes[note].length_ms / self.typical_ms).max(LEAST_SHARE)
    }

    fn phrase(&self, syllable: usize, last_note: usize) -> f64 {
        let ends_phrase = self.gap_after(last_note) > PHRASE_GAP_MS;
        if !self.by_lines || ends_phrase == self.syllables[syllable].line_end { 0.0 } else { OFF_PHRASE }
    }

    fn left_over_from(&self, syllable: usize) -> f64 {
        let ends_a_line = syllable == self.syllables.len() || self.syllables[syllable - 1].line_end;
        if ends_a_line { 0.0 } else { WORDS_LEFT_MID_LINE }
    }

    fn span(&self, syllable: usize, first_note: usize, notes: usize) -> f64 {
        let joins: f64 = (first_note..first_note + notes - 1).map(|a| self.join(a)).sum();
        joins + self.phrase(syllable, first_note + notes - 1)
    }

    fn shared(&self, first_syllable: usize, note: usize, syllables: usize) -> f64 {
        let last = first_syllable + syllables - 1;
        let lines_inside = self.syllables[first_syllable..last].iter().filter(|s| self.by_lines && s.line_end).count();
        (syllables - 1) as f64 * self.share(note) + lines_inside as f64 * LINE_ENDING_INSIDE_A_SHARE + self.phrase(last, note)
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) { (values[middle - 1] + values[middle]) / 2.0 } else { values[middle] }
}

fn is_sung_in_lines(syllables: &[Syllable]) -> bool {
    syllables.iter().filter(|s| s.line_end).count() > 1
}

type Cell = (usize, usize);

struct Table {
    cost: Vec<Vec<f64>>,
    back: Vec<Vec<Option<(Cell, Step)>>>,
}

impl Table {
    fn starting_at_nothing_sung(syllables: usize, notes: usize) -> Self {
        let mut cost = vec![vec![f64::INFINITY; notes + 1]; syllables + 1];
        cost[0][0] = 0.0;
        Table { cost, back: vec![vec![None; notes + 1]; syllables + 1] }
    }

    fn cost_at(&self, (syllable, note): Cell) -> f64 {
        self.cost[syllable][note]
    }

    fn reach(&mut self, from: Cell, to: Cell, step_cost: f64, step: Step) {
        let total = self.cost_at(from) + step_cost;
        if total < self.cost_at(to) {
            self.cost[to.0][to.1] = total;
            self.back[to.0][to.1] = Some((from, step));
        }
    }
}

fn filled(costs: &Costs) -> Table {
    let (n_s, n_n) = (costs.syllables.len(), costs.notes.len());
    let mut table = Table::starting_at_nothing_sung(n_s, n_n);
    for i in 0..n_s {
        for j in 0..n_n {
            if table.cost_at((i, j)).is_infinite() {
                continue;
            }
            for k in 1..=MOST_NOTES_A_SYLLABLE_SPANS.min(n_n - j) {
                table.reach((i, j), (i + 1, j + k), costs.span(i, j, k), Step::Span { syllable: i, first_note: j, notes: k });
            }
            for k in 2..=MOST_SYLLABLES_A_NOTE_SHARES.min(n_s - i) {
                table.reach((i, j), (i + k, j + 1), costs.shared(i, j, k), Step::Share { first_syllable: i, note: j, syllables: k });
            }
        }
    }
    table
}

fn cheapest_ending(table: &Table, costs: &Costs) -> Option<Cell> {
    let (n_s, n_n) = (costs.syllables.len(), costs.notes.len());
    let every_note_sung = (1..=n_s).map(|i| (table.cost_at((i, n_n)) + costs.left_over_from(i), (i, n_n)));
    let notes_left_unsung = (0..n_n).map(|j| (table.cost_at((n_s, j)) + (n_n - j) as f64 * NOTE_LEFT_UNSUNG, (n_s, j)));
    [(table.cost_at((n_s, n_n)), (n_s, n_n))]
        .into_iter()
        .chain(every_note_sung)
        .chain(notes_left_unsung)
        .fold(None, |best: Option<(f64, Cell)>, (total, at)| match best {
            Some((least, _)) if least <= total => best,
            _ if total.is_finite() => Some((total, at)),
            _ => best,
        })
        .map(|(_, at)| at)
}

fn walked_back(table: &Table, ending: Cell) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut at = ending;
    while let Some((from, step)) = table.back[at.0][at.1] {
        steps.push(step);
        at = from;
    }
    steps.reverse();
    steps
}

pub fn matched(notes: &[TimedNote], syllables: &[Syllable]) -> Vec<Step> {
    if notes.is_empty() || syllables.is_empty() {
        return Vec::new();
    }
    let costs = Costs {
        notes,
        syllables,
        typical_ms: median(notes.iter().map(|n| n.length_ms).collect()),
        by_lines: is_sung_in_lines(syllables),
    };
    let table = filled(&costs);
    cheapest_ending(&table, &costs).map_or_else(Vec::new, |ending| walked_back(&table, ending))
}

pub fn sung_words(steps: &[Step], syllables: &[Syllable], note_count: usize) -> Vec<String> {
    let mut sung = vec![String::new(); note_count];
    for step in steps {
        match *step {
            Step::Span { syllable, first_note, notes } => {
                sung[first_note] = syllables[syllable].text.clone();
                sung[first_note + 1..first_note + notes].fill(HELD_ON.to_string());
            }
            Step::Share { first_syllable, note, syllables: count } => {
                sung[note] = joined(&syllables[first_syllable..first_syllable + count]);
            }
        }
    }
    sung
}

fn joined(syllables: &[Syllable]) -> String {
    syllables.iter().enumerate().fold(String::new(), |mut words, (place, syllable)| {
        if place > 0 && syllable.word_start {
            words.push(' ');
        }
        words.push_str(&syllable.text);
        words
    })
}
