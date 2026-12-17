use std::collections::HashMap;

use crate::{Clip, ClipId};

use super::{CommandError, MaybeClipAt};

pub(super) struct ClipOrder {
    ids: Vec<ClipId>,
    was_at: Vec<usize>,
}

impl ClipOrder {
    pub(super) fn ids(&self) -> &[ClipId] {
        &self.ids
    }
}

pub(super) fn clip_order_after(ids: Vec<ClipId>, clips: &[MaybeClipAt]) -> Result<ClipOrder, CommandError> {
    let mut list = Blocks::of(ids);
    let mut was_at = Vec::with_capacity(clips.len());
    for (index, id, clip) in clips {
        was_at.push(list.take(*id).unwrap_or(*index));
        if clip.is_some() && !list.put(*index, *id) {
            return Err(CommandError::ClipsDoNotFit);
        }
    }
    Ok(ClipOrder { ids: list.into_ids(), was_at })
}

pub(super) fn clips_after(clips: Vec<(ClipId, Clip)>, entries: Vec<MaybeClipAt>, order: ClipOrder) -> (Vec<(ClipId, Clip)>, Vec<MaybeClipAt>) {
    let mut by_id: HashMap<ClipId, Clip> = clips.into_iter().collect();
    let mut previous: Vec<MaybeClipAt> = entries
        .into_iter()
        .zip(order.was_at)
        .map(|((_, id, clip), was_at)| (was_at, id, swapped(&mut by_id, id, clip)))
        .collect();
    previous.reverse();
    let list = order.ids.into_iter().map(|id| (id, by_id.remove(&id).expect("every id in the order has its clip"))).collect();
    (list, previous)
}

fn swapped(by_id: &mut HashMap<ClipId, Clip>, id: ClipId, clip: Option<Clip>) -> Option<Clip> {
    match clip {
        Some(clip) => by_id.insert(id, clip),
        None => by_id.remove(&id),
    }
}

const BLOCK: usize = 256;

struct Blocks {
    blocks: Vec<Vec<ClipId>>,
    block_order: Vec<usize>,
    block_of: HashMap<ClipId, usize>,
    len: usize,
}

impl Blocks {
    fn of(ids: Vec<ClipId>) -> Self {
        let mut blocks: Vec<Vec<ClipId>> = ids.chunks(BLOCK).map(<[ClipId]>::to_vec).collect();
        if blocks.is_empty() {
            blocks.push(Vec::new());
        }
        let block_of = blocks.iter().enumerate().flat_map(|(block, ids)| ids.iter().map(move |id| (*id, block))).collect();
        Blocks { block_order: (0..blocks.len()).collect(), len: ids.len(), blocks, block_of }
    }

    fn take(&mut self, id: ClipId) -> Option<usize> {
        let block = self.block_of.remove(&id)?;
        let within = self.blocks[block].iter().position(|other| *other == id).expect("an id is in the block it is listed in");
        self.blocks[block].remove(within);
        self.len -= 1;
        Some(self.ids_before(block) + within)
    }

    fn put(&mut self, at: usize, id: ClipId) -> bool {
        if at > self.len {
            return false;
        }
        let (slot, within) = self.slot_holding(at);
        let block = self.block_order[slot];
        self.blocks[block].insert(within, id);
        self.block_of.insert(id, block);
        self.len += 1;
        if self.blocks[block].len() > 2 * BLOCK {
            self.split(slot);
        }
        true
    }

    fn ids_before(&self, block: usize) -> usize {
        self.block_order.iter().take_while(|other| **other != block).map(|other| self.blocks[*other].len()).sum()
    }

    fn slot_holding(&self, at: usize) -> (usize, usize) {
        let mut before = 0;
        for (slot, block) in self.block_order.iter().enumerate() {
            let here = self.blocks[*block].len();
            if at <= before + here {
                return (slot, at - before);
            }
            before += here;
        }
        unreachable!("a place no further than the end is in the last block")
    }

    fn split(&mut self, slot: usize) {
        let tail = self.blocks[self.block_order[slot]].split_off(BLOCK);
        let new_block = self.blocks.len();
        self.block_of.extend(tail.iter().map(|id| (*id, new_block)));
        self.blocks.push(tail);
        self.block_order.insert(slot + 1, new_block);
    }

    fn into_ids(self) -> Vec<ClipId> {
        let mut blocks = self.blocks;
        self.block_order.into_iter().flat_map(|block| std::mem::take(&mut blocks[block])).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_by_one(mut ids: Vec<ClipId>, clips: &[MaybeClipAt]) -> Option<(Vec<ClipId>, Vec<usize>)> {
        let mut was_at = Vec::new();
        for (index, id, clip) in clips {
            let at = ids.iter().position(|other| other == id);
            was_at.push(at.unwrap_or(*index));
            ids.retain(|other| other != id);
            if clip.is_some() {
                if *index > ids.len() {
                    return None;
                }
                ids.insert(*index, *id);
            }
        }
        Some((ids, was_at))
    }

    fn entry(index: usize, id: u32, kept: bool) -> MaybeClipAt {
        (index, ClipId(id), kept.then(|| Clip::midi(1, Vec::new())))
    }

    fn agrees_with_one_by_one(start: u32, clips: &[MaybeClipAt]) {
        let ids: Vec<ClipId> = (0..start).map(ClipId).collect();
        let expected = one_by_one(ids.clone(), clips);
        let got = clip_order_after(ids, clips).ok().map(|order| (order.ids, order.was_at));
        assert_eq!(got, expected);
    }

    fn scattered(count: u32, ids: u32, seed: u64) -> Vec<MaybeClipAt> {
        let mut state = seed;
        let mut next = move |below: u64| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) % below
        };
        (0..count).map(|_| entry(next(u64::from(ids)) as usize, next(u64::from(ids) + 50) as u32, next(4) != 0)).collect()
    }

    #[test]
    fn entries_out_of_order_listed_twice_and_new_land_where_one_by_one_puts_them() {
        for seed in 0..20 {
            agrees_with_one_by_one(2_000, &scattered(3_000, 2_000, seed));
        }
    }

    #[test]
    fn a_block_grown_past_twice_its_size_splits_and_the_list_keeps_its_order() {
        let grown: Vec<MaybeClipAt> = (0..3 * BLOCK as u32).map(|k| entry(BLOCK / 2, 10_000 + k, true)).collect();
        let across_the_splits: Vec<MaybeClipAt> = (0..BLOCK as u32).map(|k| entry(BLOCK + 3 * k as usize, 10_000 + 2 * k, true)).collect();
        agrees_with_one_by_one(BLOCK as u32, &[grown, across_the_splits, scattered(2_000, 1_000, 7)].concat());
    }

    #[test]
    fn an_empty_list_takes_clips_from_its_start() {
        agrees_with_one_by_one(0, &[entry(0, 7, true), entry(0, 8, true), entry(2, 9, true), entry(1, 7, false)]);
    }

    #[test]
    fn a_place_past_the_end_of_the_list_the_entries_before_left_is_refused() {
        agrees_with_one_by_one(3, &[entry(1, 0, false), entry(3, 5, true)]);
        assert!(clip_order_after((0..3).map(ClipId).collect(), &[entry(1, 0, false), entry(3, 5, true)]).is_err());
    }

    #[test]
    fn a_clip_taken_out_far_past_the_end_is_still_taken_out() {
        agrees_with_one_by_one(3, &[entry(99, 1, false)]);
    }

    #[test]
    fn undoing_gives_back_each_clip_where_it_was() {
        let clips: Vec<(ClipId, Clip)> = (0..600).map(|n| (ClipId(n), Clip::midi(u64::from(n) + 1, Vec::new()))).collect();
        let entries = scattered(900, 300, 3);
        let order = clip_order_after(clips.iter().map(|(id, _)| *id).collect(), &entries).expect("fits");
        let (after, previous) = clips_after(clips.clone(), entries, order);

        let order = clip_order_after(after.iter().map(|(id, _)| *id).collect(), &previous).expect("the inverse fits");
        let (back, _) = clips_after(after, previous, order);
        assert_eq!(back, clips);
    }
}
