mod fields;
mod notes;
mod placeholders;
mod plugin_controls;
mod settings;
mod table;
mod the_old_reverb;
mod view;
mod while_recording;

use serde::Serialize;
use serde_json::Value;

pub use fields::Fields;
pub use notes::{BarsAsked, CopyAsked, CopySource, NotesTransformAsked, SUMMARY_EXAMPLE, Summarised, TransformAsked, WordsPutAsked, WriteAsked, copy_bars, put_words_on_notes, read_region, transform_notes, write_notes};
pub use placeholders::{fields_read_for, fields_read_for_an_outside_app};
pub use table::{fields_of, fields_of_each, operations_of};
pub use settings::{ClipChangeAsked, KeyAsked, MixAsked, PLUGIN_OPERATIONS, SettingsAsked, TimeSignatureAsked, TrackChangeAsked, change_clip, change_track, mix_track, set_project};
pub use while_recording::{WAIT_WHILE_RECORDING, refused_unless, refused_while};
pub use view::{NotesBehindAsked, STRIP_ICONS, SelectAsked, SetAsideAsked, VariationPickAsked, ViewAsked, ViewChangeAsked, pick_variation, set_aside_proposals, set_notes_behind, set_view};
pub use plugin_controls::{PluginControlsAsked, plugin_controls};

fn as_value(asked: Result<impl Serialize, String>) -> Result<Value, String> {
    asked.map(|asked| serde_json::to_value(asked).expect("a request the core reads is plain data"))
}

pub fn tool_request(tool: &str, fields: &Value, said: &str) -> Result<Value, String> {
    let fields = Fields::of(fields);
    match tool {
        "read_region" => as_value(read_region(fields, said)),
        "write_notes" => as_value(write_notes(fields, said)),
        "copy_bars" => as_value(copy_bars(fields, said)),
        "transform_notes" => as_value(transform_notes(fields, said)),
        "put_words_on_notes" => as_value(put_words_on_notes(fields, said)),
        "set_project" => as_value(set_project(fields, said)),
        "change_track" => as_value(change_track(fields, said)),
        "change_clip" => as_value(change_clip(fields, said)),
        "mix_track" => as_value(mix_track(fields, said)),
        "set_view" => as_value(set_view(fields, said)),
        "set_notes_behind" => as_value(set_notes_behind(fields, said)),
        "set_aside_proposals" => as_value(set_aside_proposals(fields, said)),
        "pick_variation" => as_value(pick_variation(fields, said)),
        "plugin_controls" => as_value(plugin_controls(fields, said)),
        _ => Err(format!("INVALID_INPUT: there is no tool \"{tool}\".")),
    }
}

#[cfg(test)]
mod tests;
