use saw_core::{Clip, Command, Note, Output, PPQ, PluginRef, Project, Session, Sound, StripKey, TimeSignature};

pub(crate) const BAR: u64 = 4 * PPQ;
pub(crate) const MODERATE: u8 = 90;

pub(crate) struct KeysAndKit {
    pub keys: u8,
    pub kit: u8,
    pub notes_last: u64,
}

impl KeysAndKit {
    pub fn project(&self) -> Project {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        for (name, sound, pitch) in [("Keys", Sound::Synth, self.keys), ("Kit", Sound::DrumKit, self.kit)] {
            let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(pitch, 0, self.notes_last, MODERATE)]));
            let track = project.add_track_playing(name, sound);
            project.place_clip(track, clip, 0);
        }
        project
    }

    pub fn with_on_a_track_a_bus_and_the_master(&self, bus: &str, effect: &PluginRef) -> Project {
        let mut session = Session::new(self.project());
        session.edit(vec![Command::AddBus { name: bus.to_string() }]).expect("the bus is made");
        let kit = session.project().tracks()[1].id;
        let bus = session.project().buses()[0].id;
        let mut edits = vec![Command::RouteTrack { track: kit, output: Output::Bus(bus) }];
        edits.extend(the_strips(session.project()).map(|strip| Command::AddEffect { strip, effect: effect.clone() }));
        session.edit(edits).expect("the effect goes on each");
        session.project().clone()
    }
}

pub(crate) fn the_strips(project: &Project) -> [StripKey; 3] {
    [StripKey::Track(project.tracks()[0].id), StripKey::Bus(project.buses()[0].id), StripKey::Master]
}

pub(crate) fn with_the_first_effect_off_each_strip(mut project: Project) -> Project {
    for strip in the_strips(&project) {
        project.apply(Command::RemoveEffect { strip, place: 0 }).expect("the effect comes off");
    }
    project
}
