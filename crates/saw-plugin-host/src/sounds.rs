use std::fmt::Write;

use crate::found::{Found, PluginKind};
use crate::plugin::Preset;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tried {
    pub picked: Preset,
    pub state_changed: bool,
    pub present_after: Option<Preset>,
    pub heard: bool,
}

pub fn chosen<'found>(installed: &'found [Found], asked: &str) -> Vec<&'found Found> {
    let asked_lower = asked.trim().to_lowercase();
    let by_id: Vec<&Found> = installed.iter().filter(|found| found.id == asked.trim()).collect();
    let by_name: Vec<&Found> = installed.iter().filter(|found| found.name.to_lowercase() == asked_lower).collect();
    let by_part: Vec<&Found> = installed.iter().filter(|found| found.name.to_lowercase().contains(&asked_lower)).collect();
    [by_id, by_name, by_part].into_iter().find(|matched| !matched.is_empty()).unwrap_or_default()
}

pub(crate) fn kind_words(kind: PluginKind) -> &'static str {
    match kind {
        PluginKind::Instrument => "an instrument",
        PluginKind::Effect => "an effect",
    }
}

pub(crate) fn yes_or_no(yes: bool) -> &'static str {
    if yes { "yes" } else { "no" }
}

pub(crate) fn named(preset: Option<&Preset>) -> String {
    preset.map_or_else(|| "none reported".to_string(), |preset| format!("{}  {}", preset.number, preset.name))
}

pub fn report(found: &Found, state_bytes: usize, presets: &[Preset], present: Option<&Preset>, tried: Option<&Tried>) -> String {
    let mut text = format!("{} by {} ({}), {}\nSaved state: {state_bytes} bytes\n", found.name, found.maker, found.id, kind_words(found.kind));
    let count = if presets.is_empty() { "none offered to the host".to_string() } else { presets.len().to_string() };
    let _writing_to_a_string_cannot_fail = writeln!(text, "Factory presets: {count}");
    for preset in presets {
        let _writing_to_a_string_cannot_fail = writeln!(text, "  {}", named(Some(preset)));
    }
    let _writing_to_a_string_cannot_fail = writeln!(text, "Present preset: {}", named(present));
    if let Some(tried) = tried {
        let _writing_to_a_string_cannot_fail = write!(
            text,
            "Picked {}:\n  saved state changed: {}\n  present preset now: {}\n  SAW heard the change: {}\n",
            named(Some(&tried.picked)),
            yes_or_no(tried.state_changed),
            named(tried.present_after.as_ref()),
            yes_or_no(tried.heard)
        );
    }
    text
}
