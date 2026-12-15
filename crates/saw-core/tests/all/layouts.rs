use crate::common;

use common::{new_session, saved_json};
use saw_core::{Arrangement, CHAT_WIDTHS, Layout, LayoutRefused, PaneWidths, Project, SONG_MAP_HEIGHT_AS_BUILT, SONG_MAP_HEIGHTS, SavedLayout, TRACK_LIST_WIDTHS, ToolbarItem, TrackHeads, layout_named, ready_made, saved_layouts_readable, with_layout_saved_as, with_layout_updated, without_layout};
use serde_json::json;

fn mixing() -> Layout {
    Layout {
        toolbar_hidden: vec![ToolbarItem::Pencil, ToolbarItem::Grid],
        track_heads: TrackHeads { notes_behind: false, ..TrackHeads::ALL_SHOWN },
        others_shown: false,
        clips_shown: true,
        sound_menus: true,
        pane_widths: PaneWidths { track_list: 360, chat: 420 },
        song_map_height: 240,
    }
}

fn saved(name: &str, layout: Layout) -> SavedLayout {
    SavedLayout { name: name.to_string(), layout, arrangement: Arrangement::Write }
}

#[test]
fn a_new_project_has_the_default_layout() {
    assert_eq!(new_session().project().layout(), Layout::default());
    assert_eq!(
        Layout::default(),
        Layout { toolbar_hidden: vec![], track_heads: TrackHeads::ALL_SHOWN, others_shown: true, clips_shown: false, sound_menus: false, pane_widths: PaneWidths { track_list: 280, chat: 340 }, song_map_height: 132 }
    );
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
        json!({ "toolbarHidden": ["pencil", "grid"], "trackHeads": { "pan": true, "send": true, "notesBehind": false }, "othersShown": false, "clipsShown": true, "soundMenus": true, "paneWidths": { "trackList": 360, "chat": 420 }, "songMapHeight": 240 })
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

#[test]
fn each_pane_keeps_within_its_least_and_most_width() {
    assert_eq!((*TRACK_LIST_WIDTHS.start(), *TRACK_LIST_WIDTHS.end()), (200, 480));
    assert_eq!((*CHAT_WIDTHS.start(), *CHAT_WIDTHS.end()), (280, 600));
    assert_eq!(PaneWidths { track_list: 20, chat: 9000 }.within_limits(), PaneWidths { track_list: 200, chat: 600 });
    assert_eq!(PaneWidths { track_list: 300, chat: 300 }.within_limits(), PaneWidths { track_list: 300, chat: 300 });
}

#[test]
fn setting_the_pane_widths_keeps_them_within_limits_and_marks_the_project_unsaved_with_no_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_pane_widths(PaneWidths { track_list: 1000, chat: 300 }));

    assert_eq!(s.project().pane_widths(), PaneWidths { track_list: 480, chat: 300 });
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert!(!s.set_pane_widths(PaneWidths { track_list: 480, chat: 300 }), "set already: no change");
}

#[test]
fn the_pane_widths_are_saved_with_the_project_and_left_out_at_their_defaults() {
    let mut s = new_session();
    assert_eq!(saved_json(s.project()).get("pane_widths"), None);

    s.set_pane_widths(PaneWidths { track_list: 320, chat: 500 });

    assert_eq!(saved_json(s.project())["pane_widths"], json!({ "track_list": 320, "chat": 500 }));
    assert_eq!(Project::from_file_text(&s.project().to_file_text()).unwrap().pane_widths(), PaneWidths { track_list: 320, chat: 500 });
}

#[test]
fn pane_widths_a_file_cannot_read_are_the_defaults_and_those_past_a_limit_are_brought_within_it() {
    let mut file = saved_json(&Project::demo());
    file["pane_widths"] = json!("wide");
    assert_eq!(Project::from_file_text(&file.to_string()).unwrap().pane_widths(), PaneWidths::DEFAULT);

    file["pane_widths"] = json!({ "track_list": 5000, "chat": "wide" });
    assert_eq!(Project::from_file_text(&file.to_string()).unwrap().pane_widths(), PaneWidths { track_list: 480, chat: 340 });
}

#[test]
fn a_saved_layout_brings_its_pane_widths_back() {
    let mut s = new_session();
    s.set_pane_widths(PaneWidths { track_list: 400, chat: 300 });
    let list = with_layout_saved_as(&[], "Wide tracks", s.project().layout(), Arrangement::Write).unwrap();
    s.set_pane_widths(PaneWidths::DEFAULT);

    s.set_layout(layout_named(&list, "Wide tracks").unwrap().layout.clone());

    assert_eq!(s.project().pane_widths(), PaneWidths { track_list: 400, chat: 300 });
}

#[test]
fn a_layout_kept_with_pane_widths_past_a_limit_reads_them_within_it() {
    let read: Layout = serde_json::from_value(json!({ "paneWidths": { "trackList": 10, "chat": 700 } })).unwrap();

    assert_eq!(read.pane_widths, PaneWidths { track_list: 200, chat: 600 });
}

#[test]
fn the_project_facts_give_the_pane_widths_once_moved_from_as_built() {
    let mut s = new_session();
    assert!(!s.project().overview().contains("pixels wide"), "nothing said at the widths as built");

    s.set_pane_widths(PaneWidths { track_list: 360, chat: 300 });

    assert!(s.project().overview().contains(" The track list is 360 pixels wide and the chat 300.\n"), "{}", s.project().overview());
}

#[test]
fn the_song_map_keeps_within_its_least_and_most_height() {
    assert_eq!((*SONG_MAP_HEIGHTS.start(), *SONG_MAP_HEIGHTS.end(), SONG_MAP_HEIGHT_AS_BUILT), (56, 360, 132));
    let mut s = new_session();
    assert_eq!(s.project().song_map_height(), 132);

    s.set_song_map_height(10);
    assert_eq!(s.project().song_map_height(), 56);
    s.set_song_map_height(9000);
    assert_eq!(s.project().song_map_height(), 360);
}

#[test]
fn setting_the_song_map_height_marks_the_project_unsaved_with_no_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_song_map_height(200));

    assert_eq!(s.project().song_map_height(), 200);
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert!(!s.set_song_map_height(200), "set already: no change");
}

#[test]
fn the_song_map_height_is_saved_with_the_project_and_left_out_as_built() {
    let mut s = new_session();
    assert_eq!(saved_json(s.project()).get("song_map_height"), None);

    s.set_song_map_height(240);

    assert_eq!(saved_json(s.project())["song_map_height"], json!(240));
    assert_eq!(Project::from_file_text(&s.project().to_file_text()).unwrap().song_map_height(), 240);
}

#[test]
fn a_song_map_height_a_file_cannot_read_is_as_built_and_one_past_a_limit_is_brought_within_it() {
    let mut file = saved_json(&Project::demo());
    file["song_map_height"] = json!("tall");
    assert_eq!(Project::from_file_text(&file.to_string()).unwrap().song_map_height(), 132);

    file["song_map_height"] = json!(5000);
    assert_eq!(Project::from_file_text(&file.to_string()).unwrap().song_map_height(), 360);
}

#[test]
fn a_saved_layout_brings_its_song_map_height_back_and_one_kept_past_a_limit_reads_within_it() {
    let mut s = new_session();
    s.set_song_map_height(300);
    let list = with_layout_saved_as(&[], "Tall map", s.project().layout(), Arrangement::Write).unwrap();
    s.set_song_map_height(SONG_MAP_HEIGHT_AS_BUILT);

    s.set_layout(layout_named(&list, "Tall map").unwrap().layout.clone());

    assert_eq!(s.project().song_map_height(), 300);
    let read: Layout = serde_json::from_value(json!({ "songMapHeight": 2 })).unwrap();
    assert_eq!(read.song_map_height, 56);
    let unreadable: Layout = serde_json::from_value(json!({ "songMapHeight": "tall" })).unwrap();
    assert_eq!(unreadable.song_map_height, 132);
}

#[test]
fn the_project_facts_give_the_song_map_height_once_moved_from_as_built() {
    let mut s = new_session();
    assert!(!s.project().overview().contains("song map"), "nothing said at the height as built");

    s.set_song_map_height(240);

    assert!(s.project().overview().contains(" The song map is at most 240 pixels tall.\n"), "{}", s.project().overview());
}
