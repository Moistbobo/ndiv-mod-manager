#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::picture::{decode, decode_within};

fuzz_target!(|data: &[u8]| {
    let _ = decode(data, image::ImageFormat::Png);
    let _ = decode(data, image::ImageFormat::Jpeg);
    let _ = decode_within(data, image::ImageFormat::WebP, 1024, 8 * 1024 * 1024);
});
