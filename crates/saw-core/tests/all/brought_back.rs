use saw_core::{Command, Project, Session};

#[test]
fn a_song_brought_back_from_its_safety_copy_starts_unsaved() {
    assert!(Session::brought_back(Project::demo()).has_unsaved_changes());
}

#[test]
fn a_song_brought_back_and_then_saved_has_nothing_unsaved() {
    let mut session = Session::brought_back(Project::demo());
    let point = session.save_point();
    session.mark_saved(point);
    assert!(!session.has_unsaved_changes());
}

#[test]
fn the_change_point_moves_with_each_edit_and_not_when_only_read() {
    let mut session = Session::new(Project::demo());
    let before = session.change_point();
    assert_eq!(session.change_point(), before);
    session.edit(vec![Command::SetTempo { bpm: 91.0 }]).unwrap();
    assert_ne!(session.change_point(), before);
}
