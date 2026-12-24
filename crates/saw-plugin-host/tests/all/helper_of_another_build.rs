use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use saw_plugin_host::link::Helper;

use crate::common::SAMPLE_RATE;

fn a_helper_that_says(first_line: &str) -> PathBuf {
    let folder = saw_test_folders::scratch(&format!("helper-of-another-build-{}", first_line.replace(" ", "-")));
    fs::create_dir_all(&folder).expect("a folder for the stand-in");
    let program = folder.join("stand-in");
    fs::write(&program, format!("#!/bin/sh\necho '{first_line}'\nsleep 5\n")).expect("the stand-in is written");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("the stand-in can run");
    program
}

const BEFORE_LAYOUTS_WERE_NAMED: &str = "ready";
const BEFORE_IT_NAMED_THE_KNOB_TAKEN_HOLD_OF: &str = "ready 2";

fn refusal_of_a_helper_that_says(first_line: &str) -> std::io::Error {
    let program = a_helper_that_says(first_line);
    let started = Helper::start(&program, SAMPLE_RATE);
    let _ = fs::remove_dir_all(program.parent().expect("its folder"));
    started.err().expect("refused")
}

#[test]
fn a_helper_from_a_build_before_the_regions_layout_was_named_is_refused_at_start() {
    let refused = refusal_of_a_helper_that_says(BEFORE_LAYOUTS_WERE_NAMED);
    assert_eq!(refused.kind(), ErrorKind::InvalidData);
    assert!(refused.to_string().contains("another build of SAW"), "{refused}");
}

#[test]
fn a_helper_from_a_build_before_it_named_the_knob_taken_hold_of_is_refused_at_start() {
    let refused = refusal_of_a_helper_that_says(BEFORE_IT_NAMED_THE_KNOB_TAKEN_HOLD_OF);
    assert_eq!(refused.kind(), ErrorKind::InvalidData);
    assert!(refused.to_string().contains("another build of SAW"), "{refused}");
}
