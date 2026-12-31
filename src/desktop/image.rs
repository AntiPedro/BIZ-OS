//! Small VFS images only. Decode on selection, never during compositing.
use crate::vfs::{Id, RamFs, Vfs, FILE_BYTES as LIMIT};
use alloc::vec::Vec;
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

pub(super) fn encoded(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        ["png", "jpg", "jpeg"]
            .iter()
            .any(|s| ext.eq_ignore_ascii_case(s))
    })
}
pub(super) struct Raster {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}
fn decode(data: &[u8]) -> Option<Raster> {
    const SIDE: usize = 320;
    if data.len() > LIMIT || crate::heap::used() > crate::heap::CAPACITY / 2 {
        return None;
    }
    let options = DecoderOptions::new_safe()
        .set_use_unsafe(false)
        .set_max_width(SIDE)
        .set_max_height(SIDE)
        .set_strict_mode(true);
    let reader = ZCursor::new(data);
    let (width, height, raw) = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut d = zune_png::PngDecoder::new_with_options(
            reader,
            options
                .inflate_set_limit(512 * 1024)
                .png_set_confirm_crc(true)
                .png_set_strip_to_8bit(true),
        );
        d.decode_headers().ok()?;
        let (w, h) = d.dimensions()?;
        if d.is_animated() || w > SIDE || h > SIDE || d.output_buffer_size()? > SIDE * SIDE * 4 {
            return None;
        }
        (w, h, d.decode_raw().ok()?)
    } else if data.starts_with(&[255, 216]) {
        let mut d = zune_jpeg::JpegDecoder::new_with_options(
            reader,
            options
                .jpeg_set_max_scans(8)
                .jpeg_set_max_metadata_size(LIMIT)
                .jpeg_set_out_colorspace(ColorSpace::RGB),
        );
        d.decode_headers().ok()?;
        let (w, h) = d.dimensions()?;
        if w > SIDE || h > SIDE || d.output_buffer_size()? > SIDE * SIDE * 3 {
            return None;
        }
        (w, h, d.decode().ok()?)
    } else {
        return None;
    };
    let count = width.checked_mul(height)?;
    let channels = raw.len().checked_div(count)?;
    if !(1..=4).contains(&channels) || raw.len() != channels * count {
        return None;
    }
    let mut rgb = Vec::with_capacity(count * 3);
    for px in raw.chunks_exact(channels) {
        let color = if channels < 3 {
            [px[0]; 3]
        } else {
            [px[0], px[1], px[2]]
        };
        let a = if channels == 2 || channels == 4 {
            u32::from(px[channels - 1])
        } else {
            255
        };
        rgb.extend(color.map(|v| ((u32::from(v) * a + 32 * (255 - a) + 127) / 255) as u8));
    }
    Some(Raster { width, height, rgb })
}
pub(super) fn load(fs: &RamFs, id: Id) -> Option<Raster> {
    decode(fs.read(fs.open(id, false).ok()?).ok()?)
}
#[cfg(feature = "scheduler-tests")]
pub(super) fn check() {
    for data in [
        include_bytes!("../../build/sample.png.bin").as_slice(),
        include_bytes!("../../build/sample.jpg.bin").as_slice(),
    ] {
        let raster = decode(data).expect("image decoder");
        assert_eq!((raster.width, raster.height), (16, 12));
        assert!(raster.rgb[0] > 180 && raster.rgb[2] < 90);
        assert!(decode(&data[..8]).is_none());
    }
    crate::serial::send("IMAGE CHECK OK\n");
}
