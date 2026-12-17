use crate::ClipId;

use super::{CommandError, MaybeClipAt};

pub(super) fn clip_ids_after(mut ids: Vec<ClipId>, clips: &[MaybeClipAt]) -> Result<Vec<ClipId>, CommandError> {
    for (index, id, clip) in clips {
        ids.retain(|other| other != id);
        if clip.is_some() {
            if *index > ids.len() {
                return Err(CommandError::ClipsDoNotFit);
            }
            ids.insert(*index, *id);
        }
    }
    Ok(ids)
}
