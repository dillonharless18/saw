use saw_mcp::{CHANGE_CLIP, CHANGE_TRACK, INSTRUCTIONS, LAST_PROPOSAL, LIST_PROPOSALS, PLUGIN_CONTROLS, PROJECT_OVERVIEW, READ_BARS, SELECTION_AND_VIEW, SET_PROJECT, TRANSFORM_NOTES, tools};

const MOST_CHARS_AN_APP_KEEPS: usize = 4_096;
const NAMES_OF_MODELS_AND_COMPANIES: [&str; 8] = ["Claude", "Anthropic", "GPT", "OpenAI", "Gemini", "Google", "Cursor", "Llama"];

fn description_of(tool_name: &str) -> String {
    tools().into_iter().find(|tool| tool.name == tool_name).unwrap().description.unwrap().to_string()
}

#[test]
fn the_server_instructions_fit_in_what_an_app_keeps_of_them() {
    assert!(INSTRUCTIONS.chars().count() <= MOST_CHARS_AN_APP_KEEPS, "{} characters", INSTRUCTIONS.chars().count());
}

#[test]
fn the_instructions_say_a_loops_repeats_are_changed_through_the_clips_own_bars_and_never_written_into() {
    assert!(INSTRUCTIONS.contains("a repeat plays the clip's own notes, so change those to change every repeat"));
    assert!(INSTRUCTIONS.contains("Bars reaching into repeats cannot be written, copied into or transformed"));
}

#[test]
fn set_project_tells_outside_apps_audio_does_not_follow_the_tempo() {
    assert!(description_of(SET_PROJECT).contains("Audio does not follow the tempo: an audio clip stays on its bars and plays at its own speed"));
}

#[test]
fn set_project_tells_outside_apps_a_split_audio_clips_parts_no_longer_meet_after_a_tempo_change() {
    let words = description_of(SET_PROJECT);
    assert!(words.contains("still starts at the same moment of its audio"), "{words}");
    assert!(words.contains("a slower tempo repeats a little audio at the cut, a faster one skips a little"), "{words}");
}

#[test]
fn the_instructions_and_tool_descriptions_name_no_model_or_company() {
    let descriptions: Vec<String> = tools().into_iter().map(|tool| tool.description.unwrap_or_default().to_string()).collect();
    for said in descriptions.iter().map(String::as_str).chain([INSTRUCTIONS]) {
        for name in NAMES_OF_MODELS_AND_COMPANIES {
            assert!(!said.contains(name), "{name} in {said}");
        }
    }
}

#[test]
fn the_reading_tools_only_read_and_only_the_track_and_clip_changes_can_delete() {
    for tool in tools() {
        let said = tool.annotations.unwrap();
        let reads = [PROJECT_OVERVIEW, READ_BARS, LIST_PROPOSALS, LAST_PROPOSAL, SELECTION_AND_VIEW, PLUGIN_CONTROLS].contains(&tool.name.as_ref());
        let can_delete = [CHANGE_TRACK, CHANGE_CLIP].contains(&tool.name.as_ref());
        assert_eq!(said.read_only_hint, Some(reads), "{}", tool.name);
        assert_eq!(said.destructive_hint, Some(can_delete), "{}", tool.name);
    }
}

#[test]
fn transform_notes_tells_outside_apps_velocity_is_softer_or_harder_and_louder_is_the_fader() {
    let transform_notes = description_of(TRANSFORM_NOTES);
    assert!(!transform_notes.contains("make these louder"));
    assert!(transform_notes.contains("(\"make these softer\")"));
    assert!(transform_notes.contains(
        "Velocity is for \"softer\", \"harder\" or \"play less hard\"; a plain \"quieter\" or \"louder\", \"turn it down\" or \"turn it up\", \
         about a track means its fader, with mix_track, and about the whole song set_project's master_volume."
    ));
}

#[test]
fn change_track_tells_outside_apps_to_name_an_added_track_by_its_role_not_its_sound() {
    let words = description_of(CHANGE_TRACK);
    assert!(words.contains("called name: the part's role (\"Lead\", \"Bass\", \"Drums\"), not its sound's name, or empty for \"Track\" and its place"), "{words}");
}
