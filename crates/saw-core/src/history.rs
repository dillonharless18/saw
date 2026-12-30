use std::collections::{HashMap, HashSet};

use crate::{ClipId, Command, CommandError, NoteId, NoteRef, Project};

#[derive(Debug)]
struct Step {
    id: u64,
    reversed_by: Vec<Command>,
}

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    steps_made: u64,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        commands: Vec<Command>,
    ) -> Result<Vec<NoteRef>, CommandError> {
        if changes_nothing_at_all(project, &commands) {
            return Ok(Vec::new());
        }
        let (touched, inverse) = apply_all_or_nothing(project, commands)?;
        self.push_step(inverse);
        Ok(touched)
    }

    pub(crate) fn record(&mut self, project: &Project, reversed_by: Vec<Command>) -> Option<u64> {
        if changes_nothing_at_all(project, &reversed_by) {
            return None;
        }
        Some(self.push_step(reversed_by))
    }

    fn push_step(&mut self, reversed_by: Vec<Command>) -> u64 {
        self.steps_made += 1;
        self.undo.push(Step {
            id: self.steps_made,
            reversed_by,
        });
        self.redo.clear();
        self.steps_made
    }

    pub(crate) fn next_undo(&self) -> Option<&[Command]> {
        self.undo.last().map(|step| step.reversed_by.as_slice())
    }

    pub fn undo_step_id(&self) -> Option<u64> {
        self.undo.last().map(|step| step.id)
    }

    pub(crate) fn undoes_next(&self, id: u64) -> bool {
        self.undo_step_id() == Some(id)
    }

    pub fn done_step_ids(&self) -> Vec<u64> {
        self.undo.iter().map(|step| step.id).collect()
    }

    pub(crate) fn holds(&self, id: u64) -> bool {
        self.undo.iter().chain(&self.redo).any(|step| step.id == id)
    }

    pub fn redo_step_id(&self) -> Option<u64> {
        self.redo.last().map(|step| step.id)
    }

    pub(crate) fn next_redo(&self) -> Option<&[Command]> {
        self.redo.last().map(|step| step.reversed_by.as_slice())
    }

    pub fn undo(&mut self, project: &mut Project) -> Result<Option<Vec<NoteRef>>, CommandError> {
        move_latest_step(project, &mut self.undo, &mut self.redo)
    }

    pub fn redo(&mut self, project: &mut Project) -> Result<Option<Vec<NoteRef>>, CommandError> {
        move_latest_step(project, &mut self.redo, &mut self.undo)
    }
}

fn move_latest_step(
    project: &mut Project,
    from: &mut Vec<Step>,
    onto: &mut Vec<Step>,
) -> Result<Option<Vec<NoteRef>>, CommandError> {
    let Some(step) = from.pop() else {
        return Ok(None);
    };
    match apply_all_or_nothing(project, step.reversed_by.clone()) {
        Ok((touched, inverse)) => {
            onto.push(Step {
                id: step.id,
                reversed_by: inverse,
            });
            Ok(Some(touched))
        }
        Err(error) => {
            from.push(step);
            Err(error)
        }
    }
}

pub(crate) fn changes_nothing_at_all(project: &Project, commands: &[Command]) -> bool {
    commands.iter().all(|c| project.changes_nothing(c))
}

pub(crate) fn apply_outside_history(project: &mut Project, commands: Vec<Command>) -> Result<Vec<Command>, CommandError> {
    apply_all_or_nothing(project, commands).map(|(_, inverse)| inverse)
}

fn apply_all_or_nothing(
    project: &mut Project,
    commands: Vec<Command>,
) -> Result<(Vec<NoteRef>, Vec<Command>), CommandError> {
    let mut touched: Vec<NoteRef> = Vec::new();
    let mut inverse = Vec::with_capacity(commands.len());
    let mut lookup = None;
    for command in commands {
        match project.apply_in_a_run(command, &mut lookup) {
            Ok((notes, undo)) => {
                touched.extend(notes);
                inverse.push(undo);
            }
            Err(error) => return Err(reversed(project, inverse, error)),
        }
    }
    if let Err(error) = project.within_what_saves() {
        return Err(reversed(project, inverse, error));
    }
    inverse.reverse();
    Ok((still_there_once_each(project, touched), with_deletes_together(inverse)))
}

fn reversed(project: &mut Project, inverse: Vec<Command>, error: CommandError) -> CommandError {
    for undo in inverse.into_iter().rev() {
        project.apply(undo).expect("a command just applied can be reversed");
    }
    error
}

fn with_deletes_together(commands: Vec<Command>) -> Vec<Command> {
    let mut together: Vec<Command> = Vec::with_capacity(commands.len());
    let mut run: Vec<Vec<NoteRef>> = Vec::new();
    for command in commands {
        match command {
            Command::DeleteNotes { notes } => run.push(notes),
            command => {
                together.extend(deletes_in_the_order_made(&mut run));
                together.push(command);
            }
        }
    }
    together.extend(deletes_in_the_order_made(&mut run));
    together
}

fn deletes_in_the_order_made(run: &mut Vec<Vec<NoteRef>>) -> Option<Command> {
    if run.is_empty() {
        return None;
    }
    let notes = std::mem::take(run).into_iter().rev().flatten().collect();
    Some(Command::DeleteNotes { notes })
}

fn still_there_once_each(project: &Project, touched: Vec<NoteRef>) -> Vec<NoteRef> {
    let mut seen = HashSet::with_capacity(touched.len());
    let mut in_clip: HashMap<ClipId, HashSet<NoteId>> = HashMap::new();
    touched
        .into_iter()
        .filter(|r| seen.insert(*r))
        .filter(|r| in_clip.entry(r.clip).or_insert_with(|| project.note_ids_in(r.clip)).contains(&r.note))
        .collect()
}
