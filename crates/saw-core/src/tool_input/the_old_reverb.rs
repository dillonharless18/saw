use super::fields::{Fields, text};
use crate::reverb_left_behind::THE_OLD_REVERB_WAS_TAKEN_OUT;

const OLD_REVERB_FIELDS: [(&str, &str); 3] = [("reverb_size", "the reverb's size"), ("reverb_mix", "the reverb's mix"), ("send_knobs", "the reverb send knob")];

fn refusal(what: &str) -> String {
    format!(
        "INVALID_INPUT: nothing was changed: {THE_OLD_REVERB_WAS_TAKEN_OUT}, so {what} is gone. \
         For reverb, put a reverb on a bus, SAW's Reverb with its Mix at 100 or a reverb plugin, and send tracks to that bus with sends."
    )
}

pub(super) fn refused_if_naming_the_old_reverb(fields: Fields) -> Result<(), String> {
    let named_field = OLD_REVERB_FIELDS.iter().find(|(field, _)| fields.is_given(field)).map(|(_, what)| *what);
    let operation = fields.given("operation").and_then(text);
    let names_no_bus = fields.given("name").and_then(text).is_none_or(|bus| bus.trim().is_empty());
    let named_send = (operation == Some("set_send") && names_no_bus).then_some("the reverb send");
    let curve_of_the_send = matches!(operation, Some("set_curve" | "change_point")) && fields.given("setting").and_then(text) == Some("send") && names_no_bus;
    let named_curve = curve_of_the_send.then_some("the reverb send's curve");
    named_field.or(named_send).or(named_curve).map_or(Ok(()), |what| Err(refusal(what)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Fields, refused_if_naming_the_old_reverb};

    fn refused(input: serde_json::Value) -> Option<String> {
        refused_if_naming_the_old_reverb(Fields::of(&input)).err()
    }

    #[test]
    fn each_old_reverb_field_operation_and_curve_is_refused_pointing_to_sends() {
        for (input, what) in [
            (json!({ "reverb_size": 80 }), "the reverb's size"),
            (json!({ "reverb_mix": -1 }), "the reverb's mix"),
            (json!({ "send_knobs": true }), "the reverb send knob"),
            (json!({ "operation": "set_send", "track": "Keys", "amount": 30 }), "the reverb send"),
            (json!({ "operation": "set_curve", "setting": "send", "track": "Keys", "points": [] }), "the reverb send's curve"),
            (json!({ "operation": "change_point", "setting": "send", "track": "Keys", "points": [] }), "the reverb send's curve"),
        ] {
            let refusal = refused(input).unwrap_or_else(|| panic!("{what} is refused"));
            assert!(refusal.contains(&format!("so {what} is gone")), "{refusal}");
            assert!(refusal.contains("put a reverb on a bus, SAW's Reverb with its Mix at 100 or a reverb plugin, and send tracks to that bus with sends"), "{refusal}");
        }
    }

    #[test]
    fn a_call_naming_none_of_it_passes() {
        assert_eq!(refused(json!({ "reverb_size": null, "operation": "set_curve", "setting": "pan" })), None);
        assert_eq!(refused(json!({ "master_volume": 80 })), None);
    }

    #[test]
    fn a_send_or_a_send_curve_naming_a_bus_is_a_send_to_that_bus_and_passes() {
        assert_eq!(refused(json!({ "operation": "set_send", "track": "Keys", "name": "Reverb", "amount": 30 })), None);
        assert_eq!(refused(json!({ "operation": "set_curve", "setting": "send", "track": "Keys", "name": "Reverb", "points": [] })), None);
        assert!(refused(json!({ "operation": "set_send", "track": "Keys", "name": " ", "amount": 30 })).is_some());
    }
}
