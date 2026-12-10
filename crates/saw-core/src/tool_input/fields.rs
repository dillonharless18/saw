use serde_json::{Map, Value};

use crate::PPQ;

const MOST_A_WHOLE_FLOAT_IS_EXACT: f64 = 9_007_199_254_740_991.0;

#[derive(Clone, Copy)]
pub struct Fields<'a>(Option<&'a Map<String, Value>>);

impl<'a> Fields<'a> {
    pub fn of(input: &'a Value) -> Self {
        Fields(input.as_object())
    }

    fn sent(&self, name: &str) -> Option<&'a Value> {
        self.0.and_then(|fields| fields.get(name))
    }

    pub fn given(&self, name: &str) -> Option<&'a Value> {
        self.sent(name).filter(|value| !value.is_null())
    }

    pub fn is_given(&self, name: &str) -> bool {
        self.given(name).is_some()
    }

    pub fn needed<T>(&self, name: &str, read: impl Fn(&'a Value) -> Option<T>) -> Option<T> {
        self.given(name).and_then(read)
    }

    pub fn optional<T>(&self, name: &str, read: impl Fn(&'a Value) -> Option<T>) -> Option<Option<T>> {
        match self.given(name) {
            None => Some(None),
            Some(value) => read(value).map(Some),
        }
    }

    pub fn named(&self, name_field: &str) -> Option<String> {
        self.needed(name_field, name).map(trimmed)
    }

    pub fn named_if_given(&self, name_field: &str) -> Option<Option<String>> {
        self.optional(name_field, name).map(|given| given.map(trimmed))
    }

    pub fn yes_or_no_left_out_as_no(&self, name: &str) -> Option<bool> {
        self.sent(name).map_or(Some(false), Value::as_bool)
    }
}

pub fn whole(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_f64().filter(|number| number.fract() == 0.0 && number.abs() <= MOST_A_WHOLE_FLOAT_IS_EXACT).map(|number| number as i64))
}

pub fn whole_in(value: &Value, least: i64, most: i64) -> Option<i64> {
    whole(value).filter(|number| (least..=most).contains(number))
}

pub fn whole_from_one(value: &Value) -> Option<u32> {
    whole_in(value, 1, i64::from(u32::MAX)).map(|number| number as u32)
}

pub fn bar_number(value: &Value) -> Option<u32> {
    whole_from_one(value)
}

pub const STEPS: [(&str, u64); 4] = [("1/4", PPQ), ("1/8", PPQ / 2), ("1/16", PPQ / 4), ("1/32", PPQ / 8)];

pub fn step_ticks(value: &Value) -> Option<u64> {
    let step = text(value)?;
    STEPS.iter().find(|(name, _)| *name == step).map(|(_, ticks)| *ticks)
}

pub fn step_names() -> String {
    STEPS.map(|(name, _)| name).join(", ")
}

pub fn text(value: &Value) -> Option<&str> {
    value.as_str()
}

pub fn name(value: &Value) -> Option<&str> {
    text(value).filter(|name| !name.trim().is_empty())
}

pub fn trimmed(name: &str) -> String {
    name.trim().to_string()
}

pub fn yes_or_no(value: &Value) -> Option<bool> {
    value.as_bool()
}

pub fn number(value: &Value) -> Option<f64> {
    value.as_f64()
}

pub fn refused_quoting(needs: &str, said: &str) -> String {
    format!("{needs} Got {said}")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Fields, bar_number, name, whole};

    #[test]
    fn a_number_is_whole_when_it_has_no_fraction_as_javascript_has_it() {
        assert_eq!(whole(&json!(3)), Some(3));
        assert_eq!(whole(&json!(3.0)), Some(3));
        assert_eq!(whole(&json!(-2)), Some(-2));
        assert_eq!(whole(&json!(1.5)), None);
        assert_eq!(whole(&json!("3")), None);
    }

    #[test]
    fn a_bar_number_is_whole_from_1_to_what_the_core_holds() {
        assert_eq!(bar_number(&json!(1)), Some(1));
        assert_eq!(bar_number(&json!(0xffff_ffff_u32)), Some(u32::MAX));
        assert_eq!(bar_number(&json!(0x1_0000_0000_u64)), None);
        assert_eq!(bar_number(&json!(0)), None);
    }

    #[test]
    fn a_name_is_text_that_is_not_blank() {
        assert_eq!(name(&json!(" Bass ")), Some(" Bass "));
        assert_eq!(name(&json!("  ")), None);
        assert_eq!(name(&json!(2)), None);
    }

    #[test]
    fn a_field_null_or_left_out_is_not_given_and_an_optional_one_is_then_none() {
        let input = json!({ "track": null, "bar": 2, "name": 3 });
        let fields = Fields::of(&input);
        assert!(!fields.is_given("track") && !fields.is_given("to_bar") && fields.is_given("bar"));
        assert_eq!(fields.optional("track", name), Some(None));
        assert_eq!(fields.optional("name", name), None);
        assert_eq!(fields.needed("bar", bar_number), Some(2));
    }

    #[test]
    fn a_yes_or_no_left_out_is_no_but_null_is_not_one() {
        let input = json!({ "extend": null, "every_track": true });
        let fields = Fields::of(&input);
        assert_eq!(fields.yes_or_no_left_out_as_no("left_out"), Some(false));
        assert_eq!(fields.yes_or_no_left_out_as_no("every_track"), Some(true));
        assert_eq!(fields.yes_or_no_left_out_as_no("extend"), None);
    }

    #[test]
    fn an_input_that_is_not_an_object_has_no_fields() {
        assert!(!Fields::of(&json!(null)).is_given("start_bar"));
        assert!(!Fields::of(&json!([1, 2])).is_given("start_bar"));
    }
}
