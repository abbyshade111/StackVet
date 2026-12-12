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

/// What V14.2.8's photo says of itself (ADR-161), all made up: a camera's make and model, and where it was taken, as a
/// latitude, a longitude, and a place's name. Each is text a fetched-back answer keeps: the answers `sv` reads are text
/// in which every byte that is not ASCII is replaced, so the latitude's and the longitude's three numbers are each
/// written as eight letters (a numerator and a denominator, four bytes each) that read as these words.
pub(super) const MAKE: &str = "sv-probe-camera-make";
pub(super) const MODEL: &str = "sv-probe-camera-model";
pub(super) const LATITUDE: &[u8; 24] = b"sv-probe-latitude-000000";
pub(super) const LONGITUDE: &[u8; 24] = b"sv-probe-longitude-00000";
pub(super) const PLACE: &str = "sv-probe-place-taken";

/// The one-pixel JPEG with an Exif segment after its JFIF one: the camera's make and model, and its location (GPS: north
/// and east of the made-up latitude and longitude, and the place's name).
pub(super) fn with_metadata() -> Vec<u8> {
    let jpeg = small("jpg").expect("a JPEG");
    let tiff = exif_tiff();
    let mut app1 = vec![0xff, 0xe1];
    app1.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
    app1.extend(b"Exif\0\0");
    app1.extend(tiff);
    // After the start of image (2 bytes) and the JFIF segment (18).
    [&jpeg[..20], &app1, &jpeg[20..]].concat()
}

/// Exif's TIFF structure, little-endian: the first directory holds the make, the model, and where the location's
/// directory is; that directory holds the GPS version, the latitude and the longitude with their north and east, and
/// the place's name.
fn exif_tiff() -> Vec<u8> {
    const ASCII: u16 = 2;
    const LONG: u16 = 4;
    const RATIONAL: u16 = 5;
    const UNDEFINED: u16 = 7;
    const BYTE: u16 = 1;
    fn entry(out: &mut Vec<u8>, tag: u16, kind: u16, count: usize, value: [u8; 4]) {
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend((count as u32).to_le_bytes());
        out.extend(value);
    }
    let at = |n: usize| (n as u32).to_le_bytes();
    let make = [MAKE.as_bytes(), b"\0"].concat();
    let model = [MODEL.as_bytes(), b"\0"].concat();
    let place = [b"ASCII\0\0\0".as_slice(), PLACE.as_bytes()].concat();
    // Where each piece goes: the header (8), the first directory (2 + 3 entries + 4), its make and model, then, at an
    // even place, the location's directory (2 + 6 entries + 4), its latitude, longitude, and place.
    let first = 8;
    let make_at = first + 2 + 3 * 12 + 4;
    let model_at = make_at + make.len();
    let gps = (model_at + model.len()).next_multiple_of(2);
    let lat_at = gps + 2 + 6 * 12 + 4;
    let lon_at = lat_at + LATITUDE.len();
    let place_at = lon_at + LONGITUDE.len();
    let mut out = b"II*\0".to_vec();
    out.extend(at(first));
    out.extend(3u16.to_le_bytes());
    entry(&mut out, 0x010f, ASCII, make.len(), at(make_at));
    entry(&mut out, 0x0110, ASCII, model.len(), at(model_at));
    entry(&mut out, 0x8825, LONG, 1, at(gps));
    out.extend([0; 4]);
    out.extend(&make);
    out.extend(&model);
    out.resize(gps, 0);
    out.extend(6u16.to_le_bytes());
    entry(&mut out, 0x0000, BYTE, 4, [2, 3, 0, 0]);
    entry(&mut out, 0x0001, ASCII, 2, *b"N\0\0\0");
    entry(&mut out, 0x0002, RATIONAL, 3, at(lat_at));
    entry(&mut out, 0x0003, ASCII, 2, *b"E\0\0\0");
    entry(&mut out, 0x0004, RATIONAL, 3, at(lon_at));
    entry(&mut out, 0x001c, UNDEFINED, place.len(), at(place_at));
    out.extend([0; 4]);
    out.extend(LATITUDE);
    out.extend(LONGITUDE);
    out.extend(&place);
    out
}

/// A JPEG's bytes with every Exif segment taken out, or `None` when it is not a JPEG laid out as one or holds none:
/// what the stand-in app does to a photo before it keeps it.
#[cfg(test)]
pub(super) fn without_exif(data: &[u8]) -> Option<Vec<u8>> {
    if !data.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut out = data[..2].to_vec();
    let mut at = 2;
    let mut found = false;
    while let (Some(&0xff), Some(&marker)) = (data.get(at), data.get(at + 1)) {
        let len = usize::from(u16::from_be_bytes(
            data.get(at + 2..at + 4)?.try_into().ok()?,
        ));
        let segment = data.get(at..at + 2 + len)?;
        if marker == 0xe1 && segment.get(4..10) == Some(b"Exif\0\0") {
            found = true;
        } else {
            out.extend(segment);
        }
        at += 2 + len;
        if marker == 0xda {
            out.extend(&data[at..]);
            return found.then_some(out);
        }
    }
    None
}
