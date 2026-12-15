use saw_core::{BusId, Command, Project, Session, StripKey, TimeSignature, TrackId};

fn a_track_and_a_bus() -> (Project, TrackId, BusId) {
    let project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let track = project.tracks()[0].id;
    let mut session = Session::new(project);
    session.edit(vec![Command::AddBus { name: "Drums".to_string() }]).expect("the bus is made");
    let bus = session.project().buses()[0].id;
    (session.project().clone(), track, bus)
}

#[test]
fn a_track_key_and_a_bus_key_find_their_own_strips() {
    let (project, track, bus) = a_track_and_a_bus();

    assert_eq!(project.strip(StripKey::Track(track)), Some(&project.tracks()[0].strip));
    assert_eq!(project.strip(StripKey::Bus(bus)), Some(&project.buses()[0].strip));
}

#[test]
fn the_master_key_finds_the_masters_strip_with_no_effects_in_a_new_project() {
    let (project, _, _) = a_track_and_a_bus();

    assert_eq!(project.strip(StripKey::Master).map(|master| master.effects.len()), Some(0));
}

#[test]
fn an_unknown_strip_has_no_strip_to_host_effects_on() {
    let (project, track, bus) = a_track_and_a_bus();

    assert_eq!(project.strip(StripKey::Track(TrackId(track.0 + 1))), None);
    assert_eq!(project.strip(StripKey::Bus(BusId(bus.0 + 1))), None);
}

#[test]
fn only_a_track_key_names_a_track() {
    assert_eq!(StripKey::Track(TrackId(3)).track(), Some(TrackId(3)));
    assert_eq!(StripKey::Bus(BusId(3)).track(), None);
    assert_eq!(StripKey::Master.track(), None);
}

#[test]
fn a_key_reads_as_the_strip_it_names() {
    assert_eq!(StripKey::Track(TrackId(3)).to_string(), "track 3");
    assert_eq!(StripKey::Bus(BusId(2)).to_string(), "bus 2");
    assert_eq!(StripKey::Master.to_string(), "the master");
}
