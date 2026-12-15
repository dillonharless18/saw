const SILENCE: f32 = 1e-9;

pub(crate) fn decibels(level: f32) -> f32 {
    20.0 * level.max(SILENCE).log10()
}

pub(crate) fn amplitude(decibels: f32) -> f32 {
    10f32.powf(decibels / 20.0)
}
