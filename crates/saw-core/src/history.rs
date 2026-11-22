//! The undo history: one linear list of steps, shared by hand edits and
//! (later) accepted AI proposals. A step is a batch of commands applied
//! together; it is stored as the commands that undo it.

use crate::{Command, CommandError, NoteRef, Project};

/// The commands that reverse one step, in the order to apply them.
type Step = Vec<Command>;

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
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
        self.undo.push(inverse);
        self.redo.clear();
        Ok(touched)
    }

    /// The commands the next undo would apply, if there is a step to undo.
    pub(crate) fn next_undo(&self) -> Option<&[Command]> {
        self.undo.last().map(Vec::as_slice)
    }

    /// The commands the next redo would apply, if there is a step to redo.
    pub(crate) fn next_redo(&self) -> Option<&[Command]> {
        self.redo.last().map(Vec::as_slice)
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
    match run(project, step.clone()) {
        Ok((touched, inverse)) => {
            onto.push(inverse);
            Ok(Some(touched))
        }
        Err(error) => {
            from.push(step);
            Err(error)
        }
    }
}

/// Apply `commands` in order, all or nothing. Returns the notes they created
/// or changed that still exist, and the step that reverses them.
fn run(
    project: &mut Project,
    commands: Vec<Command>,
) -> Result<(Vec<NoteRef>, Step), CommandError> {
    let mut touched: Vec<NoteRef> = Vec::new();
    let mut inverse = Step::with_capacity(commands.len());
    for command in commands {
        match project.apply_invertibly(command) {
            Ok((notes, undo)) => {
                touched.extend(notes);
                inverse.insert(0, undo);
            }
            Err(error) => {
                for undo in inverse {
                    project
                        .apply(undo)
                        .expect("a command just applied can be reversed");
                }
                return Err(error);
            }
        }
    }
    let mut seen = Vec::with_capacity(touched.len());
    touched.retain(|r| {
        let keep = project.has_note(*r) && !seen.contains(r);
        seen.push(*r);
        keep
    });
    Ok((touched, inverse))
}
