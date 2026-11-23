//! Ogg Opus (RFC 7845): the writer behind [`crate::FileFormat::Opus`] and the reader the import
//! path uses. The codec is libopus 1.6.1 from transit-opus (ADR 0048).
//!
//! The writer encodes at 48 kHz, the codec's internal rate: other session rates go through the
//! crate's streaming sinc converter ([`crate::resample`]). Mono and stereo use channel mapping
//! family 0; more channels are refused (surround Opus needs family 1 and a multistream encoder,
//! a known issue). 20 ms frames, constrained VBR at the bitrate asked for (libopus's default VBR
//! mode: the file size follows the bitrate), complexity 10, application AUDIO, signal MUSIC.
//! The OpusHead's pre-skip is the encoder's lookahead, the stream is padded with silence to the
//! next frame, and the last page's granule position trims it, so the decoded file is exactly the
//! bounce: `round(frames * 48000 / rate)` samples (RFC 7845 sections 4.2 and 4.5).

use crate::ogg::packets;
use crate::{AudioBuffer, AudioError, AudioInfo, FileFormat, Result, SampleFormat};

/// The bitrates the Bounce dialog offers for stereo, in kb/s (ADR 0048).
pub const OPUS_BITRATES_KBPS: [u16; 5] = [96, 128, 160, 192, 256];
/// The bitrates the Bounce dialog offers for mono, in kb/s: a mono stream needs about half the
/// rate of a stereo one (ADR 0048).
pub const OPUS_MONO_BITRATES_KBPS: [u16; 3] = [96, 128, 160];
/// The stereo bitrate when none is asked for.
pub const DEFAULT_OPUS_KBPS: u16 = 160;
/// The mono bitrate when none is asked for.
pub const DEFAULT_OPUS_MONO_KBPS: u16 = 96;

/// The bitrates the dialog offers for a bounce of `channels` channels.
pub fn opus_bitrates_kbps(channels: usize) -> &'static [u16] {
    if channels == 1 { &OPUS_MONO_BITRATES_KBPS } else { &OPUS_BITRATES_KBPS }
}

/// The bitrate a bounce of `channels` channels gets when none is asked for: 96 kb/s mono,
/// 160 kb/s stereo.
pub fn default_opus_kbps(channels: usize) -> u16 {
    if channels == 1 { DEFAULT_OPUS_MONO_KBPS } else { DEFAULT_OPUS_KBPS }
}

/// `OggS` with an `OpusHead` as its first packet.
pub(crate) fn is_opus(b: &[u8]) -> bool {
    // The first page: 27 header bytes, one lacing value for the 19-byte OpusHead.
    b.get(..4) == Some(b"OggS") && b.get(26).is_some_and(|&n| n >= 1) && {
        let n = usize::from(b[26]);
        b.get(27 + n..27 + n + 8) == Some(b"OpusHead")
    }
}

/// What an OpusHead says.
struct Head {
    channels: usize,
    pre_skip: u64,
    #[cfg(not(target_arch = "wasm32"))]
    gain_db: f32,
}

fn parse_head(p: &[u8]) -> Result<Head> {
    let bad = |what: &str| AudioError::Malformed(format!("OpusHead: {what}"));
    if p.len() < 19 || p.get(..8) != Some(b"OpusHead") {
        return Err(bad("missing"));
    }
    if p[8] >> 4 != 0 {
        return Err(AudioError::Unsupported(format!("Ogg Opus version {}", p[8])));
    }
    let channels = usize::from(p[9]);
    let family = p[18];
    if channels == 0 {
        return Err(bad("no channels"));
    }
    if family != 0 || channels > 2 {
        return Err(AudioError::Unsupported(format!(
            "Opus channel mapping family {family} with {channels} channels (transit reads mono and stereo Opus)"
        )));
    }
    let pre_skip = u64::from(u16::from_le_bytes([p[10], p[11]]));
    // Bytes 12..16 are the input sample rate: informational only (the decoder runs at 48 kHz).
    #[cfg(not(target_arch = "wasm32"))]
    let gain_db = f32::from(i16::from_le_bytes([p[16], p[17]])) / 256.0;
    Ok(Head {
        channels,
        pre_skip,
        #[cfg(not(target_arch = "wasm32"))]
        gain_db,
    })
}

/// The OpusHead and the samples per channel the file holds after pre-skip and end trimming.
fn layout(all: &[crate::ogg::Packet]) -> Result<(Head, u64)> {
    let head = parse_head(&all.first().ok_or_else(|| AudioError::Malformed("an empty Ogg stream".into()))?.data)?;
    if all.get(1).is_none_or(|p| p.data.get(..8) != Some(b"OpusTags")) {
        return Err(AudioError::Malformed("OpusTags missing".into()));
    }
    let last = all.iter().rev().find_map(|p| p.granule).unwrap_or(0);
    let frames = u64::try_from(last).unwrap_or(0).saturating_sub(head.pre_skip);
    Ok((head, frames))
}

fn info(head: &Head, frames: u64) -> AudioInfo {
    AudioInfo {
        format: FileFormat::Opus,
        sample_format: SampleFormat::Compressed,
        sample_rate: 48_000,
        channels: head.channels as u16,
        frames,
        bwf: None,
    }
}

/// Reads an Ogg Opus file's header and length without decoding it.
pub(crate) fn probe(b: &[u8]) -> Result<AudioInfo> {
    let all = packets(b)?;
    let (head, frames) = layout(&all)?;
    Ok(info(&head, frames))
}

/// The comments of an Ogg Opus file's OpusTags (`TITLE=...`), and its vendor string.
pub fn opus_tags(b: &[u8]) -> Result<(String, Vec<String>)> {
    let all = packets(b)?;
    let tags = &all.get(1).ok_or_else(|| AudioError::Malformed("OpusTags missing".into()))?.data;
    let bad = || AudioError::Malformed("OpusTags truncated".into());
    let mut at = 8usize;
    let read_len = |at: &mut usize| -> Result<usize> {
        let v = tags.get(*at..*at + 4).ok_or_else(bad)?;
        *at += 4;
        Ok(u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as usize)
    };
    let n = read_len(&mut at)?;
    let vendor = String::from_utf8_lossy(tags.get(at..at + n).ok_or_else(bad)?).into_owned();
    at += n;
    let count = read_len(&mut at)?;
    let mut comments = Vec::new();
    for _ in 0..count.min(4096) {
        let n = read_len(&mut at)?;
        comments.push(String::from_utf8_lossy(tags.get(at..at + n).ok_or_else(bad)?).into_owned());
        at += n;
    }
    Ok((vendor, comments))
}

/// The OpusHead's pre-skip and the last page's granule position.
pub fn opus_granules(b: &[u8]) -> Result<(u16, i64)> {
    let all = packets(b)?;
    let (head, _) = layout(&all)?;
    let last = all.iter().rev().find_map(|p| p.granule).unwrap_or(0);
    Ok((head.pre_skip as u16, last))
}

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::{Writer, decode, encode};

#[cfg(target_arch = "wasm32")]
pub(crate) fn decode(_bytes: &[u8]) -> Result<(AudioInfo, AudioBuffer)> {
    Err(AudioError::Unsupported("Opus decoding is unavailable in this browser build".into()))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn encode(_buf: &AudioBuffer, _kbps: Option<u16>, _title: Option<&str>) -> Result<Vec<u8>> {
    Err(AudioError::Unsupported("Opus encoding is unavailable in this browser build".into()))
}
