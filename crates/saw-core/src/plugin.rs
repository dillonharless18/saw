use crate::storage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRef {
    pub id: String,
    pub state: Vec<u8>,
}

impl PluginRef {
    pub(crate) fn has_no_id(&self) -> bool {
        storage::is_blank(&self.id)
    }
}
