use crate::plugin::{Parameter, Refused};

pub type Setting = (u32, f32);

pub fn settable_only(parameters: Vec<Parameter>) -> Vec<Parameter> {
    parameters.into_iter().filter(|parameter| parameter.writable).collect()
}

fn takes(control: &Parameter, value: f32) -> bool {
    (control.least..=control.most).contains(&value)
}

fn checked_one(controls: &[Parameter], (id, value): Setting) -> Result<(), Refused> {
    let control = controls
        .iter()
        .find(|control| control.id == id && control.writable)
        .ok_or_else(|| Refused(format!("this plugin has no control {id} that SAW may set")))?;
    if takes(control, value) {
        Ok(())
    } else {
        Err(Refused(format!("{} takes {} to {}, not {value}", control.name, control.least, control.most)))
    }
}

pub fn checked(controls: &[Parameter], settings: &[Setting]) -> Result<(), Refused> {
    settings.iter().try_for_each(|setting| checked_one(controls, *setting))
}
