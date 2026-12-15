use crate::common;

use common::{new_session, saved_json};
use saw_core::{Arrangement, Layout, LayoutRefused, Project, SavedLayout, ToolbarItem, TrackHeads, layout_named, ready_made, saved_layouts_readable, with_layout_saved_as, with_layout_updated, without_layout};
use serde_json::json;

fn mixing() -> Layout {
    Layout {
        toolbar_hidden: vec![ToolbarItem::Pencil, ToolbarItem::Grid],
        track_heads: TrackHeads { notes_behind: false, ..TrackHeads::ALL_SHOWN },
        others_shown: false,
        clips_shown: true,
        sound_menus: true,
    }
}

fn saved(name: &str, layout: Layout) -> SavedLayout {
    SavedLayout { name: name.to_string(), layout, arrangement: Arrangement::Write }
}

#[test]
fn a_new_project_has_the_default_layout() {
    assert_eq!(new_session().project().layout(), Layout::default());
    assert_eq!(Layout::default(), Layout { toolbar_hidden: vec![], track_heads: TrackHeads::ALL_SHOWN, others_shown: true, clips_shown: false, sound_menus: false });
}

#[test]
fn applying_a_layout_sets_every_part_and_marks_the_project_unsaved_with_no_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_layout(mixing()));

    assert_eq!(s.project().layout(), mixing());
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().layout(), mixing());
    assert!(!s.set_layout(mixing()), "applied already: no change");
}

#[test]
fn setting_the_track_heads_marks_the_project_unsaved_with_no_step_to_undo() {
    let mut s = new_session();
    let bare = TrackHeads { pan: false, send: false, notes_behind: false };

    assert!(s.set_track_heads(bare));

    assert_eq!(s.project().track_heads(), bare);
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn a_project_saved_with_a_layout_opens_with_it() {
    let mut s = new_session();
    s.set_layout(mixing());

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["track_heads"], json!({ "pan": true, "send": true, "notes_behind": false }));
    assert_eq!(back.layout(), mixing());
}

#[test]
fn every_track_head_part_shown_is_left_out_of_the_file_and_an_older_file_shows_every_part() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("track_heads"), None);

    assert_eq!(Project::from_file_text(&file.to_string()).unwrap().track_heads(), TrackHeads::ALL_SHOWN);
}

#[test]
fn track_heads_a_project_file_cannot_read_show_every_part_and_the_song_still_opens() {
    let mut file = saved_json(&Project::demo());
    file["track_heads"] = json!("hidden");

    assert_eq!(Project::from_file_text(&file.to_string()).unwrap().track_heads(), TrackHeads::ALL_SHOWN);
}

#[test]
fn a_layout_kept_as_text_reads_back_the_same() {
    let text = serde_json::to_value(mixing()).unwrap();

    assert_eq!(
        text,
        json!({ "toolbarHidden": ["pencil", "grid"], "trackHeads": { "pan": true, "send": true, "notesBehind": false }, "othersShown": false, "clipsShown": true, "soundMenus": true })
    );
    assert_eq!(serde_json::from_value::<Layout>(text).unwrap(), mixing());
}

#[test]
fn a_layout_from_an_older_saw_gives_the_parts_it_does_not_name_their_defaults() {
    let older: Layout = serde_json::from_value(json!({ "toolbarHidden": ["tempo"] })).unwrap();

    assert_eq!(older, Layout { toolbar_hidden: vec![ToolbarItem::Tempo], ..Layout::default() });
}

#[test]
fn a_layout_from_a_newer_saw_passes_over_the_parts_and_controls_it_does_not_know() {
    let newer: Layout = serde_json::from_value(json!({
        "toolbarHidden": ["tempo", "loudness_meter"],
        "arrangement": "tracks-across",
        "clipsShown": "sometimes",
        "soundMenus": true
    }))
    .unwrap();

    assert_eq!(newer, Layout { toolbar_hidden: vec![ToolbarItem::Tempo], sound_menus: true, ..Layout::default() });
}

#[test]
fn a_layout_is_saved_under_a_new_name_at_the_end_of_the_list() {
    let list = with_layout_saved_as(&[saved("Bare", Layout::default())], "  Mixing ", mixing(), Arrangement::Mix).unwrap();

    assert_eq!(list, [saved("Bare", Layout::default()), SavedLayout { arrangement: Arrangement::Mix, ..saved("Mixing", mixing()) }]);
}

#[test]
fn a_layout_needs_a_name_not_already_used_whatever_its_case() {
    let list = [saved("Mixing", mixing())];

    assert_eq!(with_layout_saved_as(&list, "   ", Layout::default(), Arrangement::Write), Err(LayoutRefused::NoName));
    assert_eq!(with_layout_saved_as(&list, "mixing", Layout::default(), Arrangement::Write), Err(LayoutRefused::NameTaken { taken: "Mixing".to_string() }));
    assert_eq!(
        LayoutRefused::NameTaken { taken: "Mix".to_string() }.to_string(),
        "a layout is already named \"Mix\": choose another name, or use View \u{25b8} Layouts \u{25b8} Update Layout to change it"
    );
}

#[test]
fn updating_a_layout_keeps_its_name_and_place_and_takes_the_new_parts() {
    let list = [saved("Mix", Layout::default()), saved("Write", Layout::default())];

    assert_eq!(
        with_layout_updated(&list, "mix", mixing(), Arrangement::Mix).unwrap(),
        [SavedLayout { arrangement: Arrangement::Mix, ..saved("Mix", mixing()) }, saved("Write", Layout::default())]
    );
}

#[test]
fn deleting_a_layout_leaves_the_others_in_order() {
    let list = [saved("Mix", mixing()), saved("Write", Layout::default()), saved("Edit", Layout::default())];

    assert_eq!(without_layout(&list, "Write").unwrap(), [saved("Mix", mixing()), saved("Edit", Layout::default())]);
}

#[test]
fn a_layout_is_found_by_its_name_whatever_its_case_and_an_unknown_name_lists_the_saved_ones() {
    let list = [saved("Mix", mixing()), saved("Write", Layout::default())];

    assert_eq!(layout_named(&list, "MIX").unwrap(), &saved("Mix", mixing()));
    let refused = layout_named(&list, "mixing").unwrap_err();
    assert_eq!(refused.to_string(), "no layout is named \"mixing\". SAW\u{2019}s own are \"Write\" and \"Mix\"; the saved layouts are: \"Mix\", \"Write\"");
    assert_eq!(with_layout_updated(&list, "mixing", mixing(), Arrangement::Write), Err(refused.clone()));
    assert_eq!(without_layout(&list, "mixing"), Err(refused));
    assert_eq!(layout_named(&[], "Mix").unwrap_err().to_string(), "no layout is named \"Mix\": SAW\u{2019}s own are \"Write\" and \"Mix\", and no layout has been saved yet");
}

#[test]
fn write_and_mix_are_saws_own_layouts_found_by_name_whatever_its_case() {
    assert_eq!(ready_made(" mix "), Some(Arrangement::Mix));
    assert_eq!(ready_made("WRITE"), Some(Arrangement::Write));
    assert_eq!(ready_made("Mixing"), None);
    assert_eq!(Arrangement::default(), Arrangement::Write);
}

#[test]
fn a_layout_cannot_be_saved_under_the_name_of_one_of_saws_own() {
    let refused = with_layout_saved_as(&[], " Mix", mixing(), Arrangement::Mix).unwrap_err();

    assert_eq!(refused, LayoutRefused::ReadyMade { asked: "Mix".to_string() });
    assert_eq!(refused.to_string(), "\"Mix\" is one of SAW\u{2019}s own layouts, \"Write\" and \"Mix\": choose another name");
}

#[test]
fn a_layout_saved_under_saws_own_names_before_they_were_taken_is_read_back_renamed_so_it_can_still_be_applied() {
    let kept = json!([
        { "name": "Mix", "layout": {}, "arrangement": "mix" },
        { "name": "Mix (saved)", "layout": {} },
        { "name": "write", "layout": {} },
    ]);

    let read = saved_layouts_readable(kept).unwrap();

    let names: Vec<&str> = read.iter().map(|each| each.name.as_str()).collect();
    assert_eq!(names, ["Mix (saved 2)", "Mix (saved)", "write (saved)"]);
    assert_eq!(read[0].arrangement, Arrangement::Mix);
}

#[test]
fn a_saved_layout_keeps_whether_it_was_in_write_or_mix_and_one_saved_before_was_in_write() {
    let kept = serde_json::to_value(SavedLayout { arrangement: Arrangement::Mix, ..saved("Mixing", mixing()) }).unwrap();
    assert_eq!(kept["arrangement"], "mix");

    let older: SavedLayout = serde_json::from_value(json!({ "name": "Old", "layout": {} })).unwrap();
    let unreadable: SavedLayout = serde_json::from_value(json!({ "name": "Odd", "layout": {}, "arrangement": "sideways" })).unwrap();

    assert_eq!((older.arrangement, unreadable.arrangement), (Arrangement::Write, Arrangement::Write));
}

#[test]
fn switching_between_write_and_mix_is_kept_for_saw_so_it_is_no_change_to_the_project_and_no_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_arrangement(Arrangement::Mix));

    assert_eq!(s.arrangement(), Arrangement::Mix);
    assert!(!s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None);
    assert!(!s.set_arrangement(Arrangement::Mix), "in Mix already: no change");
}

#[test]
fn claude_is_told_when_the_window_is_in_mix() {
    let mut s = new_session();
    assert!(!s.chat_context(&[], None).contains("Mix layout"));

    s.set_arrangement(Arrangement::Mix);

    assert!(s.chat_context(&[], None).contains("The window is in the Mix layout"));
}

#[test]
fn others_shown_that_is_not_a_switch_reads_as_shown() {
    let kept: Layout = serde_json::from_value(json!({ "othersShown": "no" })).unwrap();

    assert!(kept.others_shown);
}

#[test]
fn saved_layouts_saw_cannot_read_are_left_out_and_a_list_that_is_not_one_reads_as_none() {
    let mixed = json!([{ "name": "Mixing", "layout": { "othersShown": false } }, { "name": 7 }, "Tracking", { "name": "Tracking" }]);
    let names: Vec<String> = saved_layouts_readable(mixed).unwrap().into_iter().map(|saved| saved.name).collect();

    assert_eq!((names, saved_layouts_readable(json!({ "name": "Mixing" })).unwrap()), (vec!["Mixing".to_string(), "Tracking".to_string()], Vec::new()));
}

#[test]
fn a_saved_layout_naming_a_part_twice_reads_the_last_it_names() {
    let mut kept = serde_json::Deserializer::from_str(r#"[{ "name": "A", "name": "B", "layout": { "othersShown": true, "othersShown": false } }]"#);
    let read = saved_layouts_readable(&mut kept).unwrap();

    assert_eq!(read.iter().map(|saved| (saved.name.as_str(), saved.layout.others_shown)).collect::<Vec<_>>(), [("B", false)]);
}
