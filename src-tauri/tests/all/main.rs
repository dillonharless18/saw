#[path = "../../../crates/saw-engine/tests/counting/mod.rs"]
#[expect(dead_code, reason = "the app's tests count allocations but never measure the most bytes held, which only the engine's tests do")]
mod counting;

#[cfg(target_os = "macos")]
mod common;
#[cfg(target_os = "macos")]
mod effect_latency;
#[cfg(target_os = "macos")]
mod effect_windows;
#[cfg(target_os = "macos")]
mod helper_allocation;
#[cfg(target_os = "macos")]
mod helper_crash;
#[cfg(target_os = "macos")]
mod helper_deadline;
#[cfg(target_os = "macos")]
mod helper_effect_tracks;
#[cfg(target_os = "macos")]
mod helper_effects;
#[cfg(target_os = "macos")]
mod helper_is_a_mac_app;
#[cfg(target_os = "macos")]
mod helper_keeps_time;
#[cfg(target_os = "macos")]
mod helper_knob_curves;
#[cfg(target_os = "macos")]
mod helper_knob_turns;
#[cfg(target_os = "macos")]
mod helper_plays;
#[cfg(target_os = "macos")]
mod helper_prints;
#[cfg(target_os = "macos")]
mod helper_settle_deadline;
#[cfg(target_os = "macos")]
mod helper_start_deadline;
mod helper_told_time;
#[cfg(target_os = "macos")]
mod helpers_share_a_callback;
#[cfg(target_os = "macos")]
mod heavy_plugin_windows;
#[cfg(target_os = "macos")]
mod opening_steps;
#[cfg(target_os = "macos")]
mod plugin_controls;
#[cfg(target_os = "macos")]
mod plugin_effects_ring_out;
#[cfg(target_os = "macos")]
mod plugin_tracks;
#[cfg(target_os = "macos")]
mod plugins_that_forget;
#[cfg(target_os = "macos")]
mod plugins_restarted_keep_their_turns;
#[cfg(target_os = "macos")]
mod the_shipped_helper;
mod plugin_windows;
#[cfg(target_os = "macos")]
mod plugin_windows_at_a_swap;
mod project_fields_read_leniently;
