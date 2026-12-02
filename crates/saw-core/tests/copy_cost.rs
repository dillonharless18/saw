mod common;

use common::counting::{CountingAllocator, MIB, growth_while};
use common::{BAR, C4, SIXTEENTH, project_with};
use saw_core::{BarsCopy, Command, Note, Session};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

#[test]
fn a_copy_refused_for_adding_too_many_notes_is_refused_before_any_copy_is_made() {
    let dense = (0..20_000).map(|i| Note::new(C4, i % BAR, SIXTEENTH, 100)).collect();
    let mut s = Session::new(project_with(dense).0);
    s.edit(vec![Command::SetLength { bars: 999 }]).unwrap();
    let copy = BarsCopy { track: Some("Synth"), from_start_bar: 3, from_end_bar: 3, to_start_bar: 4, times: 400, variation: None, into: None, summary: "" };

    let (refused, grew) = growth_while(|| s.copy_bars(copy).map(|_| ()).unwrap_err().to_string());

    assert!(refused.starts_with("nothing was proposed: a proposal adds at most 20000 notes"), "{refused}");
    assert!(refused.contains("would add 8000000"), "{refused}");
    assert!(s.proposal().is_none());
    assert!(grew < 16 * MIB, "grew by {} MiB", grew / MIB);
}
