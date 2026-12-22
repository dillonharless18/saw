use std::io;

use symphonia::core::codecs::{CODEC_TYPE_ALAC, CodecParameters};
use symphonia::core::io::{BitReaderLtr, ReadBitsLtr};

use crate::wav::ReadError;

const MOST_ALAC_FRAMES_A_PACKET: u32 = 65_536;
const COOKIE_BYTES: usize = 24;
const SINGLE: u32 = 0;
const PAIR: u32 = 1;
const LOW_FREQUENCIES: u32 = 3;
const DATA: u32 = 4;
const FILL: u32 = 6;
const END: u32 = 7;
const ZERO_RUNS_BELOW_HISTORY: u32 = 128;
const RICE_PREFIX_CAP: u32 = 9;
const ZERO_RUN_BITS: u32 = 16;
const LONGEST_RICE_PREFIX: u32 = 8;
const ESCAPED_VALUE: u32 = 0xffff;

#[derive(Clone, Copy, Debug)]
pub struct AlacCookie {
    frame_length: u32,
    bit_depth: u32,
    rice_history_mult: u32,
    initial_history: u32,
    rice_limit: u32,
    channels: usize,
}

enum WalkEnd {
    DecoderStops,
    PastTheFrame,
}

impl From<io::Error> for WalkEnd {
    fn from(_: io::Error) -> WalkEnd {
        WalkEnd::DecoderStops
    }
}

type Walk = Result<(), WalkEnd>;

struct ChannelHeader {
    rice_history_mult: u32,
    order: u32,
}

impl AlacCookie {
    pub fn of(params: &CodecParameters) -> Result<Option<AlacCookie>, ReadError> {
        if params.codec != CODEC_TYPE_ALAC {
            return Ok(None);
        }
        let Some(cookie) = params.extra_data.as_deref().filter(|cookie| cookie.len() >= COOKIE_BYTES) else {
            return Ok(None);
        };
        let frame_length = u32::from_be_bytes([cookie[0], cookie[1], cookie[2], cookie[3]]);
        if !(1..=MOST_ALAC_FRAMES_A_PACKET).contains(&frame_length) {
            return Err(ReadError::CannotDecode(format!(
                "its packets are {frame_length} frames long, and SAW reads ALAC packets of 1 to {MOST_ALAC_FRAMES_A_PACKET} frames"
            )));
        }
        Ok(Some(AlacCookie {
            frame_length,
            bit_depth: u32::from(cookie[5]),
            rice_history_mult: u32::from(cookie[6]),
            initial_history: u32::from(cookie[7]),
            rice_limit: u32::from(cookie[8]),
            channels: usize::from(cookie[9]),
        }))
    }

    pub fn packet_in_bounds(&self, packet: &[u8]) -> bool {
        !matches!(self.elements(&mut BitReaderLtr::new(packet)), Err(WalkEnd::PastTheFrame))
    }

    fn elements(&self, bits: &mut BitReaderLtr) -> Walk {
        let mut next_channel = 0;
        loop {
            match bits.read_bits_leq32(3)? {
                SINGLE | LOW_FREQUENCIES => {
                    self.element(bits, false)?;
                    next_channel += 1;
                }
                PAIR if next_channel + 2 > self.channels => break,
                PAIR => {
                    self.element(bits, true)?;
                    next_channel += 2;
                }
                DATA => {
                    bits.read_bits_leq32(4)?;
                    let aligned = bits.read_bool()?;
                    let bytes = match bits.read_bits_leq32(8)? {
                        255 => 255 + bits.read_bits_leq32(8)?,
                        bytes => bytes,
                    };
                    if aligned {
                        bits.realign();
                    }
                    bits.ignore_bits(8 * bytes)?;
                }
                FILL => {
                    let bytes = match bits.read_bits_leq32(4)? {
                        15 => 14 + bits.read_bits_leq32(8)?,
                        bytes => bytes,
                    };
                    bits.ignore_bits(8 * bytes)?;
                }
                END => break,
                _ => return Err(WalkEnd::DecoderStops),
            }
            if next_channel >= self.channels {
                break;
            }
        }
        Ok(())
    }

    fn element(&self, bits: &mut BitReaderLtr, pair: bool) -> Walk {
        bits.read_bits_leq32(4)?;
        if bits.read_bits_leq32(12)? != 0 {
            return Err(WalkEnd::DecoderStops);
        }
        let partial = bits.read_bool()?;
        let shift = 8 * bits.read_bits_leq32(2)?;
        let uncompressed = bits.read_bool()?;
        if shift >= 24 || shift >= self.bit_depth {
            return Err(WalkEnd::DecoderStops);
        }
        let samples = if partial { bits.read_bits_leq32(32)? } else { self.frame_length };
        if samples > self.frame_length {
            return Err(WalkEnd::PastTheFrame);
        }
        let channels = if pair { 2 } else { 1 };
        if uncompressed {
            bits.ignore_bits(channels * samples * self.bit_depth)?;
            return Ok(());
        }
        let mid_side_shift = bits.read_bits_leq32(8)?;
        let mid_side_weight = bits.read_bits_leq32(8)?;
        if !pair && (mid_side_shift != 0 || mid_side_weight != 0) {
            return Err(WalkEnd::DecoderStops);
        }
        let headers: Vec<ChannelHeader> = (0..channels).map(|_| self.channel_header(bits)).collect::<io::Result<_>>()?;
        if headers.iter().any(|header| header.order != 0 && header.order >= samples) {
            return Err(WalkEnd::PastTheFrame);
        }
        bits.ignore_bits(channels * samples * shift)?;
        let predicted_bits = self.bit_depth - shift + u32::from(pair);
        for header in &headers {
            self.residuals(bits, header, samples, predicted_bits)?;
        }
        Ok(())
    }

    fn channel_header(&self, bits: &mut BitReaderLtr) -> io::Result<ChannelHeader> {
        bits.read_bits_leq32(8)?;
        let rice_history_mult = (bits.read_bits_leq32(3)? * self.rice_history_mult) >> 2;
        let order = bits.read_bits_leq32(5)?;
        bits.ignore_bits(16 * order)?;
        Ok(ChannelHeader { rice_history_mult, order })
    }

    fn residuals(&self, bits: &mut BitReaderLtr, header: &ChannelHeader, samples: u32, predicted_bits: u32) -> io::Result<()> {
        let mut history = self.initial_history;
        let mut sign_toggle = 0;
        let mut zeros_until = 0;
        for at in 0..samples {
            if at < zeros_until {
                continue;
            }
            let value = rice_code(bits, value_rice_parameter(history).min(self.rice_limit), predicted_bits)?.wrapping_add(sign_toggle);
            history = if value > ESCAPED_VALUE {
                ESCAPED_VALUE
            } else {
                let faded = history.wrapping_sub(header.rice_history_mult.wrapping_mul(history) >> 9);
                faded.wrapping_add(header.rice_history_mult.wrapping_mul(value))
            };
            sign_toggle = 0;
            if history < ZERO_RUNS_BELOW_HISTORY && at + 1 < samples {
                let zeros = rice_code(bits, zero_run_rice_parameter(history).min(self.rice_limit), ZERO_RUN_BITS)?;
                if zeros < ESCAPED_VALUE {
                    sign_toggle = 1;
                }
                history = 0;
                zeros_until = at.saturating_add(1).saturating_add(zeros).min(samples);
            }
        }
        Ok(())
    }
}

fn value_rice_parameter(history: u32) -> u32 {
    31 - ((history >> 9) + 3).leading_zeros()
}

fn zero_run_rice_parameter(history: u32) -> u32 {
    history.leading_zeros() - 24 + ((history + 16) >> 6)
}

fn rice_code(bits: &mut BitReaderLtr, parameter: u32, escaped_bits: u32) -> io::Result<u32> {
    let prefix = bits.read_unary_ones_capped(RICE_PREFIX_CAP)?;
    if prefix > LONGEST_RICE_PREFIX {
        return bits.read_bits_leq32(escaped_bits);
    }
    if parameter <= 1 {
        return Ok(if parameter == 1 { prefix } else { 0 });
    }
    let value = (prefix << parameter).wrapping_sub(prefix);
    let suffix = bits.read_bits_leq32(parameter - 1)?;
    if suffix == 0 {
        return Ok(value);
    }
    Ok(value.wrapping_add(suffix << 1).wrapping_add(bits.read_bit()?).wrapping_sub(1))
}
