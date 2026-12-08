const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const PAD: u8 = b'=';
const BITS_PER_DIGIT: u32 = 6;
const BYTES_PER_GROUP: usize = 3;
const DIGITS_PER_GROUP: usize = 4;

pub(crate) fn encoded(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(BYTES_PER_GROUP) * DIGITS_PER_GROUP);
    for group in bytes.chunks(BYTES_PER_GROUP) {
        let bits = group_bits(group);
        for place in 0..DIGITS_PER_GROUP {
            let digit = if place <= group.len() { ALPHABET[digit_at(bits, place)] } else { PAD };
            text.push(char::from(digit));
        }
    }
    text
}

fn group_bits(group: &[u8]) -> u32 {
    group.iter().zip([16, 8, 0]).fold(0, |bits, (&byte, shift)| bits | u32::from(byte) << shift)
}

fn digit_at(bits: u32, place: usize) -> usize {
    let shift = BITS_PER_DIGIT * (DIGITS_PER_GROUP - 1 - place) as u32;
    (bits >> shift & 0b11_1111) as usize
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NotBase64;

pub(crate) fn decoded(text: &str) -> Result<Vec<u8>, NotBase64> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(DIGITS_PER_GROUP) {
        return Err(NotBase64);
    }
    let mut bytes = Vec::with_capacity(text.len() / DIGITS_PER_GROUP * BYTES_PER_GROUP);
    let groups = text.len() / DIGITS_PER_GROUP;
    for (n, group) in text.chunks(DIGITS_PER_GROUP).enumerate() {
        let is_last = n + 1 == groups;
        let (group_bytes, kept) = group_decoded(group, is_last)?;
        bytes.extend_from_slice(&group_bytes[..kept]);
    }
    Ok(bytes)
}

fn group_decoded(group: &[u8], is_last: bool) -> Result<([u8; BYTES_PER_GROUP], usize), NotBase64> {
    let pads = group.iter().rev().take_while(|&&digit| digit == PAD).count();
    if pads > 2 || (pads > 0 && !is_last) {
        return Err(NotBase64);
    }
    let digits = &group[..DIGITS_PER_GROUP - pads];
    let bits = digits.iter().zip(0..).try_fold(0u32, |bits, (&digit, place)| {
        let value = digit_value(digit).ok_or(NotBase64)?;
        Ok(bits | value << (BITS_PER_DIGIT * (DIGITS_PER_GROUP as u32 - 1 - place)))
    })?;
    let kept = BYTES_PER_GROUP - pads;
    let group_bytes = [(bits >> 16) as u8, (bits >> 8) as u8, bits as u8];
    if group_bytes[kept..].iter().any(|&byte| byte != 0) {
        return Err(NotBase64);
    }
    Ok((group_bytes, kept))
}

fn digit_value(digit: u8) -> Option<u32> {
    ALPHABET.iter().position(|&d| d == digit).map(|place| place as u32)
}
