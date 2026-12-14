const BINARY_PROPERTY_LIST: &[u8] = b"bplist00";
pub(crate) const TRAILER: usize = 32;
pub(crate) const OFFSET_SIZE_AT: usize = 6;
const OBJECT_COUNT_AT: usize = 8;
pub(crate) const OFFSET_TABLE_AT: usize = 24;
pub(crate) const TRAILER_NUMBER: usize = 8;
pub(crate) const LENGTH_FOLLOWS: usize = 0x0f;
const LOW_NIBBLE: u8 = 0x0f;
pub(crate) const HIGH_NIBBLE_SHIFT: u8 = 4;
pub(crate) const INTEGER: u8 = 0x1;
pub(crate) const DATA: u8 = 0x4;
pub(crate) const ASCII_STRING: u8 = 0x5;
pub(crate) const UTF16_STRING: u8 = 0x6;

pub(crate) struct Layout {
    pub table_at: usize,
    pub offsets: Vec<usize>,
}

pub(crate) fn unsigned_at(bytes: &[u8], at: usize, size: usize) -> Option<usize> {
    let field = bytes.get(at..at.checked_add(size)?)?;
    (size <= size_of::<usize>()).then(|| field.iter().fold(0_usize, |value, byte| (value << 8) | usize::from(*byte)))
}

pub(crate) fn sized_object(bytes: &[u8], at: usize) -> Option<(u8, usize, usize)> {
    let marker = *bytes.get(at)?;
    let (kind, small_length) = (marker >> HIGH_NIBBLE_SHIFT, usize::from(marker & LOW_NIBBLE));
    if small_length != LENGTH_FOLLOWS {
        return Some((kind, small_length, at + 1));
    }
    let length_marker = *bytes.get(at + 1)?;
    let size = 1_usize.checked_shl(u32::from(length_marker & LOW_NIBBLE))?;
    (length_marker >> HIGH_NIBBLE_SHIFT == INTEGER).then_some(())?;
    Some((kind, unsigned_at(bytes, at + 2, size)?, at + 2 + size))
}

pub(crate) fn layout(bytes: &[u8]) -> Option<Layout> {
    bytes.starts_with(BINARY_PROPERTY_LIST).then_some(())?;
    let trailer = bytes.get(bytes.len().checked_sub(TRAILER)?..)?;
    let offset_size = usize::from(trailer[OFFSET_SIZE_AT]).max(1);
    let objects = unsigned_at(trailer, OBJECT_COUNT_AT, TRAILER_NUMBER)?;
    let table_at = unsigned_at(trailer, OFFSET_TABLE_AT, TRAILER_NUMBER)?;
    (objects <= bytes.len()).then_some(())?;
    let offsets = (0..objects).map(|object| unsigned_at(bytes, table_at.checked_add(object.checked_mul(offset_size)?)?, offset_size)).collect::<Option<Vec<usize>>>()?;
    Some(Layout { table_at, offsets })
}

fn size_holding(most: usize) -> usize {
    [1, 2, 4, 8].into_iter().find(|size| *size == size_of::<usize>() || most >> (8 * size) == 0).unwrap_or(size_of::<usize>())
}

fn big_endian(value: usize, size: usize) -> impl Iterator<Item = u8> {
    (0..size).rev().map(move |byte| (value >> (8 * byte)) as u8)
}

pub(crate) fn data_object(data: &[u8]) -> Vec<u8> {
    let length = data.len();
    if length < LENGTH_FOLLOWS {
        return [vec![(DATA << HIGH_NIBBLE_SHIFT) | length as u8], data.to_vec()].concat();
    }
    let size = size_holding(length);
    let header = [DATA << HIGH_NIBBLE_SHIFT | LENGTH_FOLLOWS as u8, (INTEGER << HIGH_NIBBLE_SHIFT) | size.trailing_zeros() as u8];
    header.into_iter().chain(big_endian(length, size)).chain(data.iter().copied()).collect()
}

pub(crate) fn with_object_replaced(bytes: &[u8], layout: &Layout, at: usize, ends: usize, object: &[u8]) -> Option<Vec<u8>> {
    let trailer = bytes.get(bytes.len().checked_sub(TRAILER)?..)?;
    let (removed, added) = (ends.checked_sub(at)?, object.len());
    let moved = |offset: usize| if offset > at { (offset + added).checked_sub(removed) } else { Some(offset) };
    let offsets = layout.offsets.iter().map(|offset| moved(*offset)).collect::<Option<Vec<usize>>>()?;
    let table_at = moved(layout.table_at)?;
    let offset_size = size_holding(offsets.iter().copied().max().unwrap_or(0));
    let mut written = [bytes.get(..at)?, object, bytes.get(ends..layout.table_at)?].concat();
    written.extend(offsets.iter().flat_map(|offset| big_endian(*offset, offset_size)));
    let mut trailer = trailer.to_vec();
    trailer[OFFSET_SIZE_AT] = offset_size as u8;
    trailer.splice(OFFSET_TABLE_AT..OFFSET_TABLE_AT + TRAILER_NUMBER, big_endian(table_at, TRAILER_NUMBER));
    written.extend(trailer);
    Some(written)
}
