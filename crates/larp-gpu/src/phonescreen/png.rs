//! A small PNG reader for the shop's catalogue pictures (8-bit RGB or
//! RGBA, grey, grey with alpha; not interlaced): what the photo tool writes
//! (`phone-mod\tools\catalog_photos.py`). Anything else is refused.

/// A picture: `width` x `height` pixels, RGB, rows top to bottom.
pub(crate) struct Image {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<[u8; 3]>,
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

/// Decodes `bytes`, or says why not.
pub(crate) fn decode(bytes: &[u8]) -> Result<Image, String> {
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("not a PNG".into());
    }
    let mut at = 8;
    let (mut width, mut height, mut channels) = (0u32, 0u32, 0usize);
    let mut idat = Vec::new();
    while at + 8 <= bytes.len() {
        let len = be32(&bytes[at..]) as usize;
        let kind = &bytes[at + 4..at + 8];
        let Some(data) = bytes.get(at + 8..at + 8 + len) else {
            return Err("cut short".into());
        };
        match kind {
            b"IHDR" if len >= 13 => {
                width = be32(data);
                height = be32(&data[4..]);
                let (depth, colour, interlace) = (data[8], data[9], data[12]);
                channels = match colour {
                    0 => 1,
                    2 => 3,
                    4 => 2,
                    6 => 4,
                    _ => return Err(format!("colour type {colour} not read")),
                };
                if depth != 8 || interlace != 0 {
                    return Err(format!("depth {depth}, interlace {interlace}: not read"));
                }
                if width == 0 || height == 0 || width > 8192 || height > 8192 {
                    return Err(format!("size {width}x{height}"));
                }
            }
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + len;
    }
    if channels == 0 || idat.is_empty() {
        return Err("no header or no data".into());
    }
    let stride = width as usize * channels;
    let mut raw = vec![0u8; (stride + 1) * height as usize];
    let (out, rc) = zlib_rs::decompress_slice(&mut raw, &idat, zlib_rs::InflateConfig::default());
    if rc != zlib_rs::ReturnCode::Ok || out.len() != raw.len() {
        return Err(format!("inflate: {rc:?}"));
    }
    // Undo each row's filter (the specification's five) in place.
    let mut prev = vec![0u8; stride];
    let mut rows = vec![0u8; stride * height as usize];
    for y in 0..height as usize {
        let line = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
        let (filter, src) = (line[0], &line[1..]);
        let row = &mut rows[y * stride..(y + 1) * stride];
        for x in 0..stride {
            let a = if x >= channels { row[x - channels] } else { 0 };
            let b = prev[x];
            let c = if x >= channels { prev[x - channels] } else { 0 };
            let add = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => {
                    let p = i16::from(a) + i16::from(b) - i16::from(c);
                    let (pa, pb, pc) = ((p - i16::from(a)).abs(), (p - i16::from(b)).abs(), (p - i16::from(c)).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                f => return Err(format!("filter {f}")),
            };
            row[x] = src[x].wrapping_add(add);
        }
        prev.copy_from_slice(row);
    }
    let pixels = rows
        .chunks_exact(channels)
        .map(|p| match channels {
            1 | 2 => [p[0]; 3],
            _ => [p[0], p[1], p[2]],
        })
        .collect();
    Ok(Image { width, height, pixels })
}
