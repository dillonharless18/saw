use super::{Outcome, Probe, TEST_BLOCK_FRAMES, TEST_BLOCKS, Tried, difference, sound_changed, tone_into};
use crate::plugin::{Frame, NoteAt, NoteEvent, Parameter, Plugin, Probed, Refused};
use crate::which_sound::another_value;

const TEST_PITCH: u8 = 60;
const TEST_VELOCITY: u8 = 100;

pub fn test_sound(plugin: &mut dyn Plugin) -> Vec<Frame> {
    plugin.reset();
    let mut heard = Vec::with_capacity(TEST_BLOCKS * TEST_BLOCK_FRAMES);
    let mut block = [Frame::SILENCE; TEST_BLOCK_FRAMES];
    for at in 0..TEST_BLOCKS {
        tone_into(&mut block, at * TEST_BLOCK_FRAMES);
        let notes = if at == 0 { vec![NoteAt { frame: 0, event: NoteEvent::On { pitch: TEST_PITCH, velocity: TEST_VELOCITY } }] } else { Vec::new() };
        plugin.render(&notes, &mut block);
        heard.extend_from_slice(&block);
    }
    plugin.render(&[NoteAt { frame: 0, event: NoteEvent::Off { pitch: TEST_PITCH } }], &mut block);
    heard
}

pub type Setter<'a> = &'a mut dyn FnMut(&mut dyn Probed, u32, f32) -> Result<(), Refused>;
pub type Settle<'a> = &'a mut dyn FnMut(&dyn Plugin);

pub(super) fn put_back(plugin: &mut dyn Plugin, from: &[u8], settle: Settle) -> Result<(), Refused> {
    plugin.set_state(from)?;
    settle(&*plugin);
    let _put_back_is_not_the_change_tried = plugin.edits();
    Ok(())
}

struct Baseline {
    heard: Vec<Frame>,
    varies_by_itself: f32,
}

fn set_and_observe(plugin: &mut dyn Probed, from: &[u8], baseline: &Baseline, parameter: &Parameter, to: f32, set: Setter, settle: Settle) -> Result<Outcome, Refused> {
    put_back(plugin, from, settle)?;
    set(plugin, parameter.id, to)?;
    settle(&*plugin);
    let heard = !plugin.edits().is_empty();
    let state_changed = plugin.state()? != from;
    let reads_back = plugin.parameters().iter().find(|read| read.id == parameter.id).map_or(f32::NAN, |read| read.value);
    let sound_changed = sound_changed(difference(&baseline.heard, &test_sound(plugin)), baseline.varies_by_itself);
    Ok(Outcome { state_changed, sound_changed, heard, reads_back })
}

pub fn probe(plugin: &mut dyn Probed, from: &[u8], chosen: &[Parameter], set: Setter, settle: Settle) -> Probe {
    let baseline = put_back(plugin, from, settle).map(|()| (test_sound(plugin), test_sound(plugin)));
    let (before, again) = match baseline {
        Ok(heard) => heard,
        Err(refused) => return Probe { varies_by_itself: f32::INFINITY, tried: Vec::new(), refused: Some(refused.0) },
    };
    let baseline = Baseline { varies_by_itself: difference(&before, &again), heard: before };
    let tried = chosen
        .iter()
        .map(|parameter| {
            let to = another_value(parameter);
            let outcome = set_and_observe(plugin, from, &baseline, parameter, to, set, settle).map_err(|refused| refused.0);
            Tried { name: parameter.name.clone(), unit: parameter.unit.clone(), from: parameter.value, to, outcome }
        })
        .collect();
    let _the_probe_leaves_the_plugin_as_it_found_it = put_back(plugin, from, settle);
    Probe { varies_by_itself: baseline.varies_by_itself, tried, refused: None }
}
