//! The undo history: one linear list of steps, shared by hand edits and
//! (later) accepted AI proposals. A step is a batch of commands applied
//! together; it is stored as the commands that undo it.

use std::collections::{HashMap, HashSet};

use crate::{ClipId, Command, CommandError, NoteId, NoteRef, Project};

/// One step: the commands that reverse it, in the order to apply them, and
/// a name it keeps as it moves between the undo and redo lists, so a caller
/// can ask for exactly this step to be undone.
#[derive(Debug)]
struct Step {
    id: u64,
    commands: Vec<Command>,
}

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// How many steps have been made, which is also the latest step's id.
    steps_made: u64,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply `commands` in order as one undo step and return the notes they
    /// created or changed. If one fails, none of them takes effect. A new
    /// step discards whatever could have been redone.
    pub fn apply(
        &mut self,
        project: &mut Project,
        commands: Vec<Command>,
    ) -> Result<Vec<NoteRef>, CommandError> {
        if commands.is_empty() {
            return Ok(Vec::new());
        }
        // A batch in which every command would change nothing is not a step.
        if commands.iter().all(|c| project.changes_nothing(c)) {
            return Ok(Vec::new());
        }
        let (touched, inverse) = run(project, commands)?;
        self.steps_made += 1;
        self.undo.push(Step {
            id: self.steps_made,
            commands: inverse,
        });
        self.redo.clear();
        Ok(touched)
    }

    /// The commands the next undo would apply, if there is a step to undo.
    pub(crate) fn next_undo(&self) -> Option<&[Command]> {
        self.undo.last().map(|step| step.commands.as_slice())
    }

    /// The id of the step the next undo would undo, if there is one. Ids are
    /// never reused, and a step keeps its id when it is undone and redone.
    pub fn undo_step_id(&self) -> Option<u64> {
        self.undo.last().map(|step| step.id)
    }

    /// The ids of the steps in effect (made and not undone), oldest first.
    pub fn done_step_ids(&self) -> Vec<u64> {
        self.undo.iter().map(|step| step.id).collect()
    }

    /// The id of the step the next redo would bring back, if there is one.
    pub fn redo_step_id(&self) -> Option<u64> {
        self.redo.last().map(|step| step.id)
    }

    /// The commands the next redo would apply, if there is a step to redo.
    pub(crate) fn next_redo(&self) -> Option<&[Command]> {
        self.redo.last().map(|step| step.commands.as_slice())
    }

    /// Undo the latest step. Returns the notes that came back or changed, or
    /// `None` if there is nothing to undo.
    pub fn undo(&mut self, project: &mut Project) -> Result<Option<Vec<NoteRef>>, CommandError> {
        reverse(project, &mut self.undo, &mut self.redo)
    }

    /// Redo the step undone last. Returns the notes that came back or
    /// changed, or `None` if there is nothing to redo.
    pub fn redo(&mut self, project: &mut Project) -> Result<Option<Vec<NoteRef>>, CommandError> {
        reverse(project, &mut self.redo, &mut self.undo)
    }
}

/// Take the latest step off `from`, apply it, and put its inverse on `onto`.
/// A step that fails (the project was changed behind the history's back)
/// stays where it was.
fn reverse(
    project: &mut Project,
    from: &mut Vec<Step>,
    onto: &mut Vec<Step>,
) -> Result<Option<Vec<NoteRef>>, CommandError> {
    let Some(step) = from.pop() else {
        return Ok(None);
    };
    match run(project, step.commands.clone()) {
        Ok((touched, inverse)) => {
            onto.push(Step {
                id: step.id,
                commands: inverse,
            });
            Ok(Some(touched))
        }
        Err(error) => {
            from.push(step);
            Err(error)
        }
    }
}

/// Apply `commands` in order, all or nothing. Returns the notes they created
/// or changed that still exist, and the commands that reverse them.
fn run(
    project: &mut Project,
    commands: Vec<Command>,
) -> Result<(Vec<NoteRef>, Vec<Command>), CommandError> {
    let mut touched: Vec<NoteRef> = Vec::new();
    let mut inverse = Vec::with_capacity(commands.len());
    for command in commands {
        match project.apply_invertibly(command) {
            Ok((notes, undo)) => {
                touched.extend(notes);
                inverse.push(undo);
            }
            Err(error) => {
                for undo in inverse.into_iter().rev() {
                    project
                        .apply(undo)
                        .expect("a command just applied can be reversed");
                }
                return Err(error);
            }
        }
    }
    inverse.reverse();
    Ok((still_there_once_each(project, touched), inverse))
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
