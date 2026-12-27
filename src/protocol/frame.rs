//! Frame encoding and a streaming decoder, the wire packet codec.

use std::time::{Duration, Instant};

use super::crc::crc16_ccitt;
use super::opcode::{FrameType, MAX_PAYLOAD, SOF};

/// Error returned by [`encode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// The payload exceeds [`MAX_PAYLOAD`] and cannot be framed.
    PayloadTooLong { len: usize },
}

impl core::fmt::Display for FrameError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            FrameError::PayloadTooLong { len } => {
                write!(f, "payload too long: {len} bytes (max {MAX_PAYLOAD})")
            }
        }
    }
}

impl core::error::Error for FrameError {}

/// Decoded frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub ty: FrameType,
    pub seq: u8,
    pub payload: Vec<u8>,
}

/// Encode a frame: `[SOF][TYPE][SEQ][LEN_LO][LEN_HI][PAYLOAD..][CRC_LO][CRC_HI]`.
pub fn encode(ty: FrameType, seq: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    if payload.len() > MAX_PAYLOAD {
        return Err(FrameError::PayloadTooLong { len: payload.len() });
    }
    let len = payload.len() as u16;
    let len_lo = (len & 0xFF) as u8;
    let len_hi = (len >> 8) as u8;

    let mut crc_input = Vec::with_capacity(4 + payload.len());
    crc_input.push(ty as u8);
    crc_input.push(seq);
    crc_input.push(len_lo);
    crc_input.push(len_hi);
    crc_input.extend_from_slice(payload);
    let crc = crc16_ccitt(&crc_input);

    let mut frame = Vec::with_capacity(7 + payload.len());
    frame.push(SOF);
    frame.push(ty as u8);
    frame.push(seq);
    frame.push(len_lo);
    frame.push(len_hi);
    frame.extend_from_slice(payload);
    frame.push((crc & 0xFF) as u8);
    frame.push((crc >> 8) as u8);
    Ok(frame)
}

/// The bytes of one frame follow each other, so a pause this long inside one means its end was lost.
const CUT_AFTER: Duration = Duration::from_millis(50);

/// Bytes of a frame around its payload: SOF, type, SEQ and length before it, the CRC after.
const HEADER: usize = 5;
const CRC: usize = 2;

/// A streaming frame decoder that invokes a callback per valid, CRC-checked, known-opcode frame.
///
/// A port can open partway through a frame, and bytes can be lost, so a damaged frame's length may
/// cover the frames behind it. Those are read again from the byte after the damaged frame's SOF.
#[derive(Debug, Default)]
pub struct FrameDecoder {
    // Bytes not yet read into a frame, from an SOF on.
    buf: Vec<u8>,
    // How far into `buf` the last damaged frame's length reaches: a false SOF in there isn't counted.
    damaged: usize,
    last_byte: Option<Instant>,
    crc_error_count: u64,
}

impl FrameDecoder {
    /// Decoder in the idle (scanning-for-SOF) state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Frames dropped as damaged: a failed CRC, or an end that never came.
    pub fn crc_error_count(&self) -> u64 {
        self.crc_error_count
    }

    /// Feed `data`, invoking `on_frame` once per valid, known-opcode frame.
    pub fn feed(&mut self, data: &[u8], mut on_frame: impl FnMut(DecodedFrame)) {
        if data.is_empty() {
            return;
        }
        self.last_byte = Some(Instant::now());
        self.buf.extend_from_slice(data);
        self.scan(&mut on_frame);
    }

    /// Call when a read returned nothing: drops a frame whose end was lost, and reads what followed it.
    pub fn idle(&mut self, mut on_frame: impl FnMut(DecodedFrame)) {
        if self.last_byte.is_none_or(|t| t.elapsed() < CUT_AFTER) {
            return;
        }
        while !self.buf.is_empty() {
            self.drop_damaged(0, self.buf.len());
            self.buf.remove(0);
            self.damaged -= 1;
            self.scan(&mut on_frame);
        }
    }

    fn scan(&mut self, on_frame: &mut impl FnMut(DecodedFrame)) {
        let mut at = 0;
        loop {
            let Some(skip) = self.buf[at..].iter().position(|&b| b == SOF) else {
                at = self.buf.len();
                break;
            };
            at += skip;
            let rest = &self.buf[at..];
            if rest.len() < HEADER {
                break;
            }
            let len = usize::from(u16::from_le_bytes([rest[3], rest[4]]));
            if len > MAX_PAYLOAD {
                at += 1;
                continue;
            }
            let (body, total) = (HEADER + len, HEADER + len + CRC);
            if rest.len() < total {
                break;
            }
            if crc16_ccitt(&rest[1..body]) != u16::from_le_bytes([rest[body], rest[body + 1]]) {
                self.drop_damaged(at, at + total);
                at += 1;
                continue;
            }
            if let Ok(ty) = FrameType::try_from(rest[1]) {
                on_frame(DecodedFrame {
                    ty,
                    seq: rest[2],
                    payload: rest[HEADER..body].to_vec(),
                });
            }
            at += total;
        }
        self.buf.drain(..at);
        self.damaged = self.damaged.saturating_sub(at);
    }

    fn drop_damaged(&mut self, start: usize, end: usize) {
        if start >= self.damaged {
            self.crc_error_count += 1;
        }
        self.damaged = self.damaged.max(end);
    }
}
