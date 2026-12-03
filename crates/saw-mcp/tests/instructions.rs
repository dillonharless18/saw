use saw_mcp::{INSTRUCTIONS, tools};

const MOST_CHARS_AN_APP_KEEPS: usize = 4_096;
const NAMES_OF_MODELS_AND_COMPANIES: [&str; 8] = ["Claude", "Anthropic", "GPT", "OpenAI", "Gemini", "Google", "Cursor", "Llama"];

#[test]
fn the_server_instructions_fit_in_what_an_app_keeps_of_them() {
    assert!(INSTRUCTIONS.chars().count() <= MOST_CHARS_AN_APP_KEEPS, "{} characters", INSTRUCTIONS.chars().count());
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
fn every_tool_only_reads() {
    for tool in tools() {
        assert_eq!(tool.annotations.and_then(|said| said.read_only_hint), Some(true), "{}", tool.name);
    }
}
