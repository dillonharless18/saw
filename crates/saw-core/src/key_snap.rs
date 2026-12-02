use crate::Project;

impl Project {
    pub fn key_snap(&self) -> bool {
        self.key_snap
    }

    pub fn set_key_snap(&mut self, on: bool) -> bool {
        let changed = self.key_snap != on;
        self.key_snap = on;
        changed
    }
}
