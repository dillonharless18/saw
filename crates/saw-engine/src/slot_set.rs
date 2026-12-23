use crate::LEVEL_SLOTS;

const SLOTS_A_WORD: usize = u64::BITS as usize;
const WORDS: usize = LEVEL_SLOTS.div_ceil(SLOTS_A_WORD);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct SlotSet([u64; WORDS]);

impl SlotSet {
    pub fn add(&mut self, slot: usize) {
        if let Some(word) = self.0.get_mut(slot / SLOTS_A_WORD).filter(|_| slot < LEVEL_SLOTS) {
            *word |= 1 << (slot % SLOTS_A_WORD);
        }
    }

    pub fn holds(&self, slot: usize) -> bool {
        self.0.get(slot / SLOTS_A_WORD).is_some_and(|word| word & (1 << (slot % SLOTS_A_WORD)) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_set_holds_every_slot_added_to_it_and_no_other_up_to_the_last_strip() {
        let mut set = SlotSet::default();
        let added = [0, 1, SLOTS_A_WORD - 1, LEVEL_SLOTS - 1];
        added.into_iter().for_each(|slot| set.add(slot));
        set.add(LEVEL_SLOTS);

        assert!((0..=LEVEL_SLOTS).all(|slot| set.holds(slot) == added.contains(&slot)));
    }
}
