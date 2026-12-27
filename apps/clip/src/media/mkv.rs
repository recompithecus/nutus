//! Raw frames with their own times, for `ffmpeg` to encode: a Matroska
//! stream of uncompressed RGBA, written to its pipe. A raw video pipe has
//! no times, and a recording's frames are not evenly spaced; Matroska is
//! the smallest container `ffmpeg` reads from a pipe that carries a time
//! with each frame. Times are in microseconds.

use std::io::{self, Write};

fn id(out: &mut Vec<u8>, id: u32) {
    let bytes = id.to_be_bytes();
    let first = bytes.iter().position(|byte| *byte != 0).unwrap_or(3);
    out.extend_from_slice(&bytes[first..]);
}

/// A size in eight bytes: the marker, then 56 bits.
fn size(out: &mut Vec<u8>, n: u64) {
    out.push(0x01);
    out.extend_from_slice(&n.to_be_bytes()[1..]);
}

fn element(out: &mut Vec<u8>, name: u32, body: &[u8]) {
    id(out, name);
    size(out, body.len() as u64);
    out.extend_from_slice(body);
}

fn uint(out: &mut Vec<u8>, name: u32, value: u64) {
    element(out, name, &value.to_be_bytes());
}

/// The stream's head for `width` × `height` RGBA frames: the EBML header,
/// a segment of unknown size, its info and its one video track.
pub fn head(width: u32, height: u32) -> Vec<u8> {
    let mut ebml = Vec::new();
    uint(&mut ebml, 0x4286, 1);
    uint(&mut ebml, 0x42F7, 1);
    uint(&mut ebml, 0x42F2, 4);
    uint(&mut ebml, 0x42F3, 8);
    element(&mut ebml, 0x4282, b"matroska");
    uint(&mut ebml, 0x4287, 4);
    uint(&mut ebml, 0x4285, 2);
    let mut info = Vec::new();
    // Nanoseconds a tick: 1000, so times are microseconds.
    uint(&mut info, 0x2AD7B1, 1000);
    element(&mut info, 0x4D80, b"denial-clip");
    element(&mut info, 0x5741, b"denial-clip");
    let mut video = Vec::new();
    uint(&mut video, 0xB0, width as u64);
    uint(&mut video, 0xBA, height as u64);
    element(&mut video, 0x2EB524, b"RGBA");
    let mut track = Vec::new();
    uint(&mut track, 0xD7, 1);
    uint(&mut track, 0x73C5, 1);
    uint(&mut track, 0x83, 1);
    uint(&mut track, 0x9C, 0);
    element(&mut track, 0x86, b"V_UNCOMPRESSED");
    element(&mut track, 0xE0, &video);
    let mut tracks = Vec::new();
    element(&mut tracks, 0xAE, &track);
    let mut out = Vec::new();
    element(&mut out, 0x1A45_DFA3, &ebml);
    // The segment: its size is not known while frames still come.
    id(&mut out, 0x1853_8067);
    out.extend_from_slice(&[0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
    element(&mut out, 0x1549_A966, &info);
    element(&mut out, 0x1654_AE6B, &tracks);
    out
}

/// What comes before a frame's pixels: a cluster at `micros` holding one
/// block group: how long the frame lasts, then its block of `len` bytes.
pub fn frame_head(micros: u64, lasts: u64, len: usize) -> Vec<u8> {
    let mut time = Vec::new();
    uint(&mut time, 0xE7, micros);
    let mut duration = Vec::new();
    uint(&mut duration, 0x9B, lasts);
    // The block: track 1, no offset from the cluster's time, no lacing.
    let block_head = [0x81, 0x00, 0x00, 0x00];
    let mut block = Vec::new();
    id(&mut block, 0xA1);
    size(&mut block, (block_head.len() + len) as u64);
    block.extend_from_slice(&block_head);
    let mut group = Vec::new();
    id(&mut group, 0xA0);
    size(&mut group, (duration.len() + block.len() + len) as u64);
    group.extend_from_slice(&duration);
    group.extend_from_slice(&block);
    let mut out = Vec::new();
    id(&mut out, 0x1F43_B675);
    size(&mut out, (time.len() + group.len() + len) as u64);
    out.extend_from_slice(&time);
    out.extend_from_slice(&group);
    out
}

/// Writes one frame shown at `seconds` for `lasts` seconds.
pub fn write_frame(out: &mut impl Write, seconds: f64, lasts: f64, pixels: &[u8]) -> io::Result<()> {
    let micros = |seconds: f64| (seconds.max(0.0) * 1e6).round() as u64;
    out.write_all(&frame_head(micros(seconds), micros(lasts).max(1), pixels.len()))?;
    out.write_all(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_names_matroska_raw_rgba_and_the_size() {
        let head = head(1216, 2688);
        assert_eq!(head[..4], [0x1A, 0x45, 0xDF, 0xA3]);
        let has = |needle: &[u8]| head.windows(needle.len()).any(|window| window == needle);
        assert!(has(b"matroska") && has(b"V_UNCOMPRESSED") && has(b"RGBA"));
        assert!(has(&[0xB0, 0x01, 0, 0, 0, 0, 0, 0, 0x08, 0, 0, 0, 0, 0, 0, 0x04, 0xC0]), "the width, 1216");
        assert!(has(&[0x18, 0x53, 0x80, 0x67, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]), "a segment of unknown size");
    }

    #[test]
    fn a_frame_carries_its_own_time_in_microseconds() {
        let mut out = Vec::new();
        write_frame(&mut out, 0.8, 0.05, &[9; 16]).unwrap();
        // Cluster, its size, then the time: 800000 = 0x0C3500.
        assert_eq!(out[..4], [0x1F, 0x43, 0xB6, 0x75]);
        let size = u64::from_be_bytes(out[4..12].try_into().unwrap()) & 0x00FF_FFFF_FFFF_FFFF;
        assert_eq!(size as usize, out.len() - 12);
        assert_eq!(out[12], 0xE7);
        assert_eq!(out[13..21], [0x01, 0, 0, 0, 0, 0, 0, 0x08]);
        assert_eq!(out[21..29], 800_000u64.to_be_bytes());
        assert_eq!(out[out.len() - 16..], [9; 16]);
        assert_eq!(out[out.len() - 20..out.len() - 16], [0x81, 0, 0, 0]);
        // The group, then how long the frame lasts: 50000 = 0xC350.
        assert_eq!((out[29], out[38]), (0xA0, 0x9B));
        assert_eq!(out[47..55], 50_000u64.to_be_bytes());
    }
}
