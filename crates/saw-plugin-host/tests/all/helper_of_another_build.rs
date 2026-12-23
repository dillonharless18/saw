use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use saw_plugin_host::link::Helper;

use crate::common::SAMPLE_RATE;

fn a_helper_that_says(first_line: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-helper-of-another-build-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a folder for the stand-in");
    let program = folder.join("stand-in");
    fs::write(&program, format!("#!/bin/sh\necho '{first_line}'\nsleep 5\n")).expect("the stand-in is written");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("the stand-in can run");
    program
}

#[test]
fn a_helper_from_a_build_before_the_regions_layout_was_named_is_refused_at_start() {
    let program = a_helper_that_says("ready");
    let started = Helper::start(&program, SAMPLE_RATE);
    let _ = fs::remove_dir_all(program.parent().expect("its folder"));
    let refused = started.err().expect("refused");
    assert_eq!(refused.kind(), ErrorKind::InvalidData);
    assert!(refused.to_string().contains("another build of SAW"), "{refused}");
}
