use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use saw_plugin_host::assigning::own_data;
use saw_plugin_host::sound_files::{Findings, Load, NotSwitched, Probed, PutBack, SoundFile, another_sound, estimated_tokens, listing, missing_beside, report, sound_file, sound_paths_in, summary, switch_probe, with_sound_path};
use saw_plugin_host::sound_folders::{first_held, listed_under, root_holding};
use saw_plugin_host::{Frame, NoteAt, Plugin, Refused};

const GALAXY_PAD: &str = "Instruments/53__Syntronik Galaxy/Factory/Synth Pad/80's Sci-Fi Movie.st3i";
const GALAXY_PAD_TOO: &str = "Instruments/53__Syntronik Galaxy/Factory/Synth Pad/Glass Choir.st3i";
const GALAXY_BASS: &str = "Instruments/53__Syntronik Galaxy/Factory/Bass/Deep Sub.st3i";
const MISSING: &str = "Instruments/53__Syntronik Galaxy/Factory/Synth Pad/SAW probe - no such sound.st3i";

fn data_object(data: &[u8]) -> Vec<u8> {
    if data.len() < 15 {
        return [vec![0x40 | u8::try_from(data.len()).expect("short")], data.to_vec()].concat();
    }
    [vec![0x4f, 0x11], u16::try_from(data.len()).expect("not long").to_be_bytes().to_vec(), data.to_vec()].concat()
}

fn ascii_object(text: &str) -> Vec<u8> {
    if text.len() < 15 {
        return [vec![0x50 | u8::try_from(text.len()).expect("short")], text.as_bytes().to_vec()].concat();
    }
    [vec![0x5f, 0x10, u8::try_from(text.len()).expect("not long")], text.as_bytes().to_vec()].concat()
}

fn property_list(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = b"bplist00".to_vec();
    let mut offsets = Vec::new();
    for object in objects {
        offsets.extend(u16::try_from(bytes.len()).expect("a small list").to_be_bytes());
        bytes.extend(object);
    }
    let table_at = bytes.len() as u64;
    bytes.extend(offsets);
    bytes.extend([0; 6]);
    bytes.extend([2, 1]);
    bytes.extend((objects.len() as u64).to_be_bytes());
    bytes.extend(0_u64.to_be_bytes());
    bytes.extend(table_at.to_be_bytes());
    bytes
}

fn state_holding(own: &[u8]) -> Vec<u8> {
    property_list(&[ascii_object("data"), data_object(b"small"), data_object(own), ascii_object("name")])
}

fn xml_naming(path: &str) -> Vec<u8> {
    format!("<Syntronik><Part Volume=\"0.8\" InstrumentPath=\"{path}\" Pan=\"0.5\"/></Syntronik>").into_bytes()
}

fn state_naming(path: &str) -> Vec<u8> {
    state_holding(&xml_naming(path))
}

fn length_prefixed(path: &str) -> Vec<u8> {
    let mut own = b"IKST\x01\x00\x00\x00".to_vec();
    own.extend(u32::try_from(path.len()).expect("short").to_le_bytes());
    own.extend(path.as_bytes());
    own.extend(b"\x02\x00\x00\x00tail");
    own
}

fn file(path: &str) -> SoundFile {
    sound_file(path).expect("a sound file")
}

#[test]
fn a_sound_files_path_in_the_saved_state_is_found_and_other_text_is_not() {
    let state = state_holding(b"<Part Name=\"Lead\" Url=\"https://ikmultimedia.com/a.html\" InstrumentPath=\"Instruments/53__Syntronik Galaxy/Factory/Bass/Deep Sub.st3i\" Folder=\"Factory/Bass\"/>");
    assert_eq!(sound_paths_in(&state), vec![GALAXY_BASS.to_string()]);
    assert!(sound_paths_in(&state_holding(b"<Part Name=\"Lead\"/>")).is_empty());
}

#[test]
fn a_sound_file_shows_its_folders_without_iks_numbers_and_its_name_without_the_extension() {
    let pad = file(GALAXY_PAD);
    assert_eq!(pad.path, GALAXY_PAD);
    assert_eq!(pad.folders, vec!["Instruments", "Syntronik Galaxy", "Factory", "Synth Pad"]);
    assert_eq!(pad.name, "80's Sci-Fi Movie");
    assert_eq!(sound_file("no-extension"), None);
}

#[test]
fn the_listing_names_every_sound_under_its_folder_and_the_summary_counts_them() {
    let files = [file(GALAXY_PAD), file(GALAXY_BASS), file(GALAXY_PAD_TOO)];
    assert_eq!(
        listing(&files),
        "Instruments › Syntronik Galaxy › Factory › Bass: Deep Sub\nInstruments › Syntronik Galaxy › Factory › Synth Pad: 80's Sci-Fi Movie; Glass Choir\n"
    );
    assert_eq!(summary(&files), "Instruments › Syntronik Galaxy › Factory › Bass (1)\nInstruments › Syntronik Galaxy › Factory › Synth Pad (2)\n");
    assert_eq!(estimated_tokens("12345678"), 2);
    assert_eq!(estimated_tokens("123456789"), 3);
}

#[test]
fn another_sound_is_taken_from_the_same_folder_first_and_a_missing_one_sits_beside_the_present_one() {
    let files = [file(GALAXY_BASS), file(GALAXY_PAD), file(GALAXY_PAD_TOO)];
    assert_eq!(another_sound(&files, GALAXY_PAD).map(|sound| sound.path.as_str()), Some(GALAXY_PAD_TOO));
    assert_eq!(another_sound(&files, "Instruments/Other/Lone.st3i").map(|sound| sound.path.as_str()), Some(GALAXY_BASS));
    assert_eq!(another_sound(&[file(GALAXY_PAD)], GALAXY_PAD), None);
    assert_eq!(missing_beside(GALAXY_PAD), MISSING);
}

#[test]
fn a_path_between_quotes_is_switched_and_the_rest_of_the_state_still_reads() {
    let written = with_sound_path(&state_naming(GALAXY_PAD), GALAXY_PAD, GALAXY_BASS).expect("switched");
    assert_eq!(own_data(&written), xml_naming(GALAXY_BASS).as_slice());
    assert_eq!(sound_paths_in(&written), vec![GALAXY_BASS.to_string()]);
}

#[test]
fn a_path_written_xml_escaped_is_switched_and_the_new_one_is_written_escaped() {
    let escaped = |path: &str| path.replace('\'', "&apos;");
    let state = state_holding(&xml_naming(&escaped(GALAXY_PAD)));
    let written = with_sound_path(&state, GALAXY_PAD, "Instruments/53__Syntronik Galaxy/Factory/Bass/Bob's Sub.st3i").expect("switched");
    assert_eq!(own_data(&written), xml_naming("Instruments/53__Syntronik Galaxy/Factory/Bass/Bob&apos;s Sub.st3i").as_slice());
}

#[test]
fn a_path_between_tags_is_switched() {
    let own = |path: &str| format!("<Part><InstrumentPath>{path}</InstrumentPath></Part>").into_bytes();
    let written = with_sound_path(&state_holding(&own(GALAXY_PAD)), GALAXY_PAD, GALAXY_BASS).expect("switched");
    assert_eq!(own_data(&written), own(GALAXY_BASS).as_slice());
}

#[test]
fn a_path_after_its_own_length_is_switched_with_the_length_rewritten() {
    let written = with_sound_path(&state_holding(&length_prefixed(GALAXY_PAD)), GALAXY_PAD, GALAXY_BASS).expect("switched");
    assert_eq!(own_data(&written), length_prefixed(GALAXY_BASS).as_slice());
}

#[test]
fn a_path_held_as_a_string_in_a_property_list_inside_the_plugins_data_is_switched() {
    let nested = |path: &str| property_list(&[ascii_object("InstrumentPath"), ascii_object(path), ascii_object("Volume")]);
    let written = with_sound_path(&state_holding(&nested(GALAXY_PAD)), GALAXY_PAD, GALAXY_BASS).expect("switched");
    assert_eq!(sound_paths_in(&written), vec![GALAXY_BASS.to_string()]);
    assert_eq!(sound_paths_in(own_data(&written)), vec![GALAXY_BASS.to_string()]);
}

#[test]
fn a_path_that_is_absent_twice_or_in_a_shape_not_known_is_refused_and_nothing_is_written() {
    assert_eq!(with_sound_path(&state_naming(GALAXY_PAD), GALAXY_BASS, GALAXY_PAD_TOO), Err(NotSwitched::NotFound));
    let twice = state_holding(format!("<A P=\"{GALAXY_PAD}\"/><B P=\"{GALAXY_PAD}\"/>").as_bytes());
    assert_eq!(with_sound_path(&twice, GALAXY_PAD, GALAXY_BASS), Err(NotSwitched::MoreThanOnce(2)));
    let bare = state_holding(format!("x{GALAXY_PAD}x").as_bytes());
    assert_eq!(with_sound_path(&bare, GALAXY_PAD, GALAXY_BASS), Err(NotSwitched::UnknownShape));
}

fn scratch_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-sound-files-{name}-{}", process::id()));
    let _a_folder_left_by_an_earlier_run_is_replaced = fs::remove_dir_all(&folder);
    folder
}

fn made(root: &Path, relative: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("a folder")).expect("folder made");
    fs::write(path, b"").expect("file made");
}

#[test]
fn a_folder_is_listed_by_file_name_with_the_sounds_extension_only_and_the_root_holding_a_path_is_found() {
    let root = scratch_folder("listed");
    for relative in [GALAXY_PAD, GALAXY_BASS, "Instruments/53__Syntronik Galaxy/Samples/pad.wav", ".hidden/Ghost.st3i", "Instruments/Loose.ST3I"] {
        made(&root, relative);
    }
    let listed = listed_under(&root, "st3i").expect("listed");
    assert_eq!(listed, vec!["Instruments/53__Syntronik Galaxy/Factory/Bass/Deep Sub.st3i", GALAXY_PAD, "Instruments/Loose.ST3I"]);
    let elsewhere = scratch_folder("elsewhere");
    assert_eq!(root_holding(&[elsewhere.clone(), root.clone()], GALAXY_PAD), Some(root.clone()));
    assert_eq!(root_holding(std::slice::from_ref(&elsewhere), GALAXY_PAD), None);
    let paths = ["Effects/Reverb/Hall.ir".to_string(), GALAXY_PAD.to_string()];
    assert_eq!(first_held(&[elsewhere, root.clone()], &paths), Some((GALAXY_PAD.to_string(), root.clone())));
    fs::remove_dir_all(root).expect("scratch folder removed");
}

#[derive(Clone, Copy, PartialEq)]
enum Takes {
    AFileItHas,
    NothingEdited,
    AnythingButDriftsOnReload,
}

struct Sampler {
    has: Vec<String>,
    takes: Takes,
    loads: u32,
    state: Vec<u8>,
}

impl Sampler {
    fn on(path: &str, takes: Takes) -> Sampler {
        Sampler { has: vec![GALAXY_PAD.to_string(), GALAXY_PAD_TOO.to_string()], takes, loads: 0, state: state_naming(path) }
    }
}

impl Plugin for Sampler {
    fn render(&mut self, _notes: &[NoteAt], _audio: &mut [Frame]) {}

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(self.state.clone())
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.loads += 1;
        let path = sound_paths_in(state).into_iter().next().unwrap_or_default();
        match self.takes {
            Takes::NothingEdited if self.loads < 3 => Ok(()),
            Takes::AFileItHas | Takes::NothingEdited if !self.has.contains(&path) => Err(Refused(format!("no file {path}"))),
            Takes::AnythingButDriftsOnReload if self.loads == 3 => {
                self.state = [state, b" "].concat();
                Ok(())
            }
            _ => {
                self.state = state.to_vec();
                Ok(())
            }
        }
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}
}

fn probed(takes: Takes) -> (Probed, Vec<String>) {
    let mut plugin = Sampler::on(GALAXY_PAD, takes);
    let from = plugin.state().expect("a state");
    let mut asked = Vec::new();
    let probed = switch_probe(&mut plugin, &from, GALAXY_PAD, GALAXY_PAD_TOO, MISSING, &mut |_| {}, &mut |name| {
        asked.push(name.to_string());
        "yes".to_string()
    });
    (probed, asked)
}

fn took(path: &str) -> Load {
    Load::Took { paths: vec![path.to_string()], window: "yes".to_string() }
}

#[test]
fn a_plugin_that_loads_a_file_it_has_switches_refuses_a_missing_one_and_is_put_back_exactly() {
    let (probed, asked) = probed(Takes::AFileItHas);
    assert_eq!(probed.to_another, took(GALAXY_PAD_TOO));
    assert_eq!(probed.to_missing, Load::Refused(format!("no file {MISSING}")));
    assert_eq!(probed.put_back, PutBack::Exactly);
    assert_eq!(asked, vec!["Glass Choir".to_string(), "80's Sci-Fi Movie".to_string()]);
}

#[test]
fn a_plugin_that_ignores_an_edited_state_is_seen_to_stay_on_its_sound() {
    let (probed, _) = probed(Takes::NothingEdited);
    assert_eq!(probed.to_another, took(GALAXY_PAD));
    assert_eq!(probed.to_missing, took(GALAXY_PAD));
    assert_eq!(probed.put_back, PutBack::Exactly);
}

#[test]
fn a_plugin_whose_state_drifts_on_reload_is_put_back_on_the_same_sound_and_one_that_takes_a_missing_file_says_so() {
    let (probed, _) = probed(Takes::AnythingButDriftsOnReload);
    assert_eq!(probed.to_missing, took(MISSING));
    assert_eq!(probed.put_back, PutBack::SameSound);
}

#[test]
fn a_state_that_cannot_be_edited_is_not_loaded_and_the_plugin_is_left_as_it_was() {
    let mut plugin = Sampler::on(GALAXY_PAD, Takes::AnythingButDriftsOnReload);
    plugin.state = state_holding(format!("x{GALAXY_PAD}x").as_bytes());
    let from = plugin.state.clone();
    let probed = switch_probe(&mut plugin, &from, GALAXY_PAD, GALAXY_PAD_TOO, MISSING, &mut |_| {}, &mut |_| String::new());
    assert_eq!(probed.to_another, Load::NotWritten(NotSwitched::UnknownShape));
    assert_eq!(probed.put_back, PutBack::Exactly);
    assert_eq!(plugin.loads, 1);
}

#[test]
fn the_report_says_where_the_sounds_are_how_big_their_listing_is_and_what_each_load_did() {
    let (probed, _) = probed(Takes::AFileItHas);
    let findings = Findings {
        plugin: "Syntronik 2".to_string(),
        paths: vec![GALAXY_PAD.to_string()],
        root: Ok("/Users/Shared/IK Multimedia/Syntronik 2".to_string()),
        sounds: vec![file(GALAXY_PAD), file(GALAXY_PAD_TOO), file(GALAXY_BASS)],
        probed: Some(probed),
    };
    let text = report(&findings);
    for expected in [
        "1. Sound files named in the saved state: \"Instruments/53__Syntronik Galaxy/Factory/Synth Pad/80's Sci-Fi Movie.st3i\"",
        "2. The sound folder: /Users/Shared/IK Multimedia/Syntronik 2",
        "3. Sounds listed by file name: 3 in 2 folders",
        "Whole listing: 143 characters, about 36 tokens",
        "Instruments › Syntronik Galaxy › Factory › Synth Pad (2)",
        "4. Switching to \"Glass Choir\": the plugin took it; the saved state now names \"Instruments/53__Syntronik Galaxy/Factory/Synth Pad/Glass Choir.st3i\"; the window showed it: yes",
        "5. A file that is not there (\"SAW probe - no such sound\"): the plugin refused: no file",
        "6. Your sound put back: exactly, byte for byte",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }
}

#[test]
fn the_report_says_why_nothing_was_switched_when_the_state_names_no_sound_file_or_its_folder_is_not_found() {
    let findings = Findings { plugin: "Syntronik 2".to_string(), paths: Vec::new(), root: Err(vec!["/Users/Shared/IK Multimedia".to_string()]), sounds: Vec::new(), probed: None };
    let text = report(&findings);
    assert!(text.contains("1. Sound files named in the saved state: none"), "{text}");
    assert!(text.contains("2. The sound folder: not found in \"/Users/Shared/IK Multimedia\""), "{text}");
    assert!(text.contains("4. Not tried"), "{text}");
}

#[test]
fn a_new_path_that_is_not_plain_ascii_is_written_into_a_nested_property_list_as_utf16_and_reads_back() {
    let nested = property_list(&[ascii_object("InstrumentPath"), ascii_object(GALAXY_PAD)]);
    let café = "Instruments/53__Syntronik Galaxy/Factory/Keys/Café Piano.st3i";
    let written = with_sound_path(&state_holding(&nested), GALAXY_PAD, café).expect("switched");
    assert_eq!(sound_paths_in(&written), vec![café.to_string()]);
}

#[test]
fn a_saved_property_list_holding_the_path_as_a_string_and_no_data_is_switched() {
    let state = property_list(&[ascii_object("InstrumentPath"), ascii_object(GALAXY_PAD)]);
    let written = with_sound_path(&state, GALAXY_PAD, GALAXY_BASS).expect("switched");
    assert_eq!(sound_paths_in(&written), vec![GALAXY_BASS.to_string()]);
}

#[test]
fn a_path_between_quotes_in_data_that_is_not_xml_is_written_as_it_is_and_refused_if_it_holds_the_quote() {
    let json = |path: &str| format!("{{\"instrumentPath\": \"{path}\"}}").into_bytes();
    let keys_and_pads = "Instruments/Keys & Pads/Soft <Warm>.st3i";
    let written = with_sound_path(&state_holding(&json(GALAXY_PAD)), GALAXY_PAD, keys_and_pads).expect("switched");
    assert_eq!(own_data(&written), json(keys_and_pads).as_slice());
    assert_eq!(with_sound_path(&state_holding(&json(GALAXY_PAD)), GALAXY_PAD, "Instruments/Say \"Hi\".st3i"), Err(NotSwitched::UnknownShape));
}

#[test]
fn a_path_that_is_absolute_or_climbs_out_of_its_folder_is_held_by_no_sound_folder() {
    let root = scratch_folder("absolute");
    made(&root, GALAXY_PAD);
    let absolute = root.join(GALAXY_PAD).display().to_string();
    assert_eq!(root_holding(std::slice::from_ref(&root), &absolute), None);
    assert_eq!(root_holding(&[root.join("Instruments")], &format!("../{GALAXY_PAD}")), None);
    fs::remove_dir_all(root).expect("scratch folder removed");
}
