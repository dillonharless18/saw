use crate::property_list::{DATA, Layout, data_object, layout, sized_object, with_object_replaced};

struct DataAt {
    at: usize,
    starts: usize,
    ends: usize,
}

fn data_numbered(state: &[u8], layout: &Layout, index: usize) -> Option<DataAt> {
    let at = *layout.offsets.get(index)?;
    let (kind, length, starts) = sized_object(state, at)?;
    let ends = starts.checked_add(length).filter(|ends| *ends <= state.len())?;
    (kind == DATA).then_some(DataAt { at, starts, ends })
}

fn largest_data_index(state: &[u8], layout: &Layout) -> Option<usize> {
    (0..layout.offsets.len()).filter_map(|index| Some((index, data_numbered(state, layout, index)?))).max_by_key(|(_, data)| data.ends - data.starts).map(|(index, _)| index)
}

pub(crate) fn own_index(state: &[u8]) -> Option<usize> {
    layout(state).and_then(|layout| largest_data_index(state, &layout))
}

pub(crate) fn own_data_numbered(state: &[u8], index: Option<usize>) -> Option<&[u8]> {
    let Some(layout) = layout(state) else { return Some(state) };
    let data = data_numbered(state, &layout, index?)?;
    Some(&state[data.starts..data.ends])
}

pub(crate) fn with_data_numbered(state: &[u8], index: Option<usize>, own: &[u8]) -> Option<Vec<u8>> {
    let Some(layout) = layout(state) else { return Some(own.to_vec()) };
    let data = data_numbered(state, &layout, index?)?;
    with_object_replaced(state, &layout, data.at, data.ends, &data_object(own))
}

pub fn own_data(state: &[u8]) -> &[u8] {
    own_data_numbered(state, own_index(state)).unwrap_or(state)
}

pub fn with_own_data(state: &[u8], own: &[u8]) -> Option<Vec<u8>> {
    with_data_numbered(state, own_index(state), own)
}
