pub(crate) const BINARY_PROPERTY_LIST: &[u8] = b"bplist00";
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
    Some(Layout { offsets })
}
