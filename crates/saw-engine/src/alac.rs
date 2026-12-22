use symphonia::core::codecs::{CODEC_TYPE_ALAC, CodecParameters};

use crate::wav::ReadError;

const MOST_ALAC_FRAMES_A_PACKET: u32 = 65_536;
const COOKIE_BYTES: usize = 24;

pub fn check_alac_frame_length(params: &CodecParameters) -> Result<(), ReadError> {
    let Some(cookie) = params.extra_data.as_deref().filter(|cookie| params.codec == CODEC_TYPE_ALAC && cookie.len() >= COOKIE_BYTES) else {
        return Ok(());
    };
    let frame_length = u32::from_be_bytes([cookie[0], cookie[1], cookie[2], cookie[3]]);
    if !(1..=MOST_ALAC_FRAMES_A_PACKET).contains(&frame_length) {
        return Err(ReadError::CannotDecode(format!(
            "its packets are {frame_length} frames long, and SAW reads ALAC packets of 1 to {MOST_ALAC_FRAMES_A_PACKET} frames"
        )));
    }
    Ok(())
}
