use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use saw_core::{Command, PluginRef, Project, Session, Sound, TimeSignature};
use saw_engine::create_engine;
use saw_lib::helper_bundle::bundled_in_place_of_older_bundles;
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers};
use saw_plugin_host::link::Helper;
use saw_plugin_host::{Deadline, Reply, Request};

use crate::common::{FAKE_HEAVY, FAKE_TONE, LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE};

fn the_shipped_helper() -> &'static Path {
    static IN_ITS_BUNDLE: OnceLock<PathBuf> = OnceLock::new();
    IN_ITS_BUNDLE.get_or_init(|| bundled_in_place_of_older_bundles(Path::new(env!("CARGO_BIN_EXE_saw-plugin-helper"))).expect("the shipped helper is bundled as an app"))
}

fn loaded_in_the_shipped_helper(id: &str) -> Reply {
    let (mut helper, _asker) = Helper::start(the_shipped_helper(), SAMPLE_RATE).expect("the helper starts");
    helper.answer(&Request::Load { id: id.to_string() }).expect("the helper answers")
}

#[test]
fn the_shipped_helper_refuses_every_fake_plugin() {
    for id in [FAKE_TONE, FAKE_HEAVY] {
        assert!(matches!(loaded_in_the_shipped_helper(id), Reply::Refused { .. }), "{id} is refused");
    }
}

#[test]
fn a_project_naming_a_fake_plugin_leaves_that_track_not_started_in_the_shipped_helper() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let track = project.add_track_playing("Heavy", Sound::Synth);
    let mut session = Session::new(project);
    session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(PluginRef { id: FAKE_HEAVY.to_string(), state: Vec::new() }) }]).expect("the plugin is set");
    let start = HelperStart { program: the_shipped_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);
    let mut helpers = PluginHelpers::new(start);

    helpers.follow(session.project(), &mut engine);

    assert_eq!(helpers.missing(), vec![track]);
}

#[test]
fn the_shipped_helper_carries_the_helpers_info_plist() {
    let info = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("helper/Info.plist")).expect("the helper's Info.plist is read");
    let program = std::fs::read(the_shipped_helper()).expect("the shipped helper is read");
    assert!(program.windows(info.len()).any(|window| window == info.as_slice()));
}
