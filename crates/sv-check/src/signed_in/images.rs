//! The images V5.2.6's probe sends (ADR-161): a real small one of a kind, one pixel that an image reader opens, and one
//! whose header says it is 30,000 by 30,000 pixels while the file holds about a kilobyte. A reader that believes the
//! header sets aside room for 900 million pixels before it has read any of them; that is a pixel flood.
//!
//! Each is built here byte by byte, with no library: a GIF, a PNG (grey, eight bits, its data stored uncompressed in
//! zlib's own framing), and a baseline JPEG (grey, every block flat, with Huffman tables of a single code). Unlike the
//! stand-ins in `uploads/kind.rs`, which are a kind's opening bytes and a marker, these are whole images.

use super::archives::crc32;

/// The width and the height the flooding image's header says.
pub(super) const FLOOD_SIDE: u16 = 30_000;

/// The bytes of image data the flooding image holds: far short of what its header says, and small enough for an upload
/// limit of a few kilobytes.
const FILL: usize = 1024;

/// A real image of the kind named by `ext` (`gif`, `png`, or `jpg`), one pixel each way.
pub(super) fn small(ext: &str) -> Option<Vec<u8>> {
    image(ext, 1, None)
}

/// An image of the kind named by `ext` whose header says `FLOOD_SIDE` by `FLOOD_SIDE` pixels, holding `FILL` bytes of
/// image data.
pub(super) fn flood(ext: &str) -> Option<Vec<u8>> {
    image(ext, FLOOD_SIDE, Some(FILL))
}

fn image(ext: &str, side: u16, fill: Option<usize>) -> Option<Vec<u8>> {
    match ext {
        "gif" => Some(gif(side, fill)),
        "png" => Some(png(side, fill)),
        "jpg" => Some(jpeg(side, fill)),
        _ => None,
    }
}

/// A GIF with a two-colour table, black and white. One pixel is the codes clear, black, end, at two bits a colour; the
/// flood is a clear code and then nothing but black, which LZW reads whatever its code width has grown to.
fn gif(side: u16, fill: Option<usize>) -> Vec<u8> {
    let [lo, hi] = side.to_le_bytes();
    let mut out = b"GIF89a".to_vec();
    out.extend([lo, hi, lo, hi, 0x80, 0, 0]);
    out.extend([0, 0, 0, 0xff, 0xff, 0xff]);
    out.extend([b',', 0, 0, 0, 0, lo, hi, lo, hi, 0]);
    out.push(2);
    let data = match fill {
        None => vec![0x44, 0x01],
        Some(n) => {
            let mut d = vec![0u8; n];
            d[0] = 0x04;
            d
        }
    };
    for block in data.chunks(255) {
        out.push(block.len() as u8);
        out.extend(block);
    }
    out.push(0);
    out.push(b';');
    out
}

/// A PNG of one grey channel at eight bits. One pixel is a row of a filter byte and a black pixel; the flood is zeros,
/// the start of its first row.
fn png(side: u16, fill: Option<usize>) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let typed = [kind.as_slice(), data].concat();
        out.extend(&typed);
        out.extend(crc32(&typed).to_be_bytes());
    }
    let raw = vec![0u8; fill.unwrap_or(2)];
    let side = u32::from(side).to_be_bytes();
    let mut header = [side, side].concat();
    header.extend([8, 0, 0, 0, 0]);
    // zlib: no compression (deflate's stored block, final), then the Adler-32 of the data.
    let len = raw.len() as u16;
    let mut zlib = vec![0x78, 0x01, 0x01];
    zlib.extend(len.to_le_bytes());
    zlib.extend((!len).to_le_bytes());
    zlib.extend(&raw);
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), &x| {
        let a = (a + u32::from(x)) % 65_521;
        (a, (b + a) % 65_521)
    });
    zlib.extend((b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// A baseline JPEG of one grey channel. Its tables quantize by one and code a single value each, zero, as the one-bit
/// code `0`; so every eight-by-eight block is two bits, "no change from the last block" and "nothing more in it". One
/// pixel is one block, padded with ones as JPEG pads; the flood is blocks of zero bits.
fn jpeg(side: u16, fill: Option<usize>) -> Vec<u8> {
    let [hi, lo] = side.to_be_bytes();
    let mut out = vec![0xff, 0xd8];
    out.extend([
        0xff, 0xe0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0,
    ]);
    out.extend([0xff, 0xdb, 0, 67, 0]);
    out.extend([1u8; 64]);
    out.extend([0xff, 0xc0, 0, 11, 8, hi, lo, hi, lo, 1, 1, 0x11, 0]);
    for class in [0x00, 0x10] {
        out.extend([0xff, 0xc4, 0, 20, class, 1]);
        out.extend([0u8; 15]);
        out.push(0);
    }
    out.extend([0xff, 0xda, 0, 8, 1, 1, 0x00, 0, 63, 0]);
    match fill {
        None => out.push(0x3f),
        Some(n) => out.extend(vec![0u8; n]),
    }
    out.extend([0xff, 0xd9]);
    out
}

/// The width and the height an image's header says, for a GIF, a PNG, or a JPEG: what the stand-in app reads to refuse
/// an image too large in pixels. Only a header laid out as the kind's is read (a GIF's image descriptor where its
/// colour table ends, a PNG's `IHDR` first, a JPEG's frame among its segments), so the stand-in files of
/// `uploads/kind.rs`, a kind's opening bytes and then text, are no size at all.
#[cfg(test)]
pub(super) fn says(data: &[u8]) -> Option<(u32, u32)> {
    let le = |i: usize| {
        Some(u32::from(u16::from_le_bytes(
            data.get(i..i + 2)?.try_into().ok()?,
        )))
    };
    let be16 = |i: usize| {
        Some(u32::from(u16::from_be_bytes(
            data.get(i..i + 2)?.try_into().ok()?,
        )))
    };
    let be32 = |i: usize| Some(u32::from_be_bytes(data.get(i..i + 4)?.try_into().ok()?));
    if data.starts_with(b"GIF8") {
        let flags = *data.get(10)?;
        let table = if flags & 0x80 == 0 {
            0
        } else {
            3 << ((flags & 7) + 1)
        };
        return (data.get(13 + table) == Some(&b',')).then_some((le(6)?, le(8)?));
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return (data.get(12..16) == Some(b"IHDR")).then_some((be32(16)?, be32(20)?));
    }
    if data.starts_with(&[0xff, 0xd8]) {
        let mut at = 2;
        while let (Some(&0xff), Some(&marker)) = (data.get(at), data.get(at + 1)) {
            if (0xc0..=0xc2).contains(&marker) {
                return Some((be16(at + 7)?, be16(at + 5)?));
            }
            at += 2 + be16(at + 2)? as usize;
        }
    }
    None
}
