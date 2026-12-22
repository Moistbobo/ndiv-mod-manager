#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::picture::decode;

fuzz_target!(|data: &[u8]| {
    let _ = decode(data, image::ImageFormat::Png);
    let _ = decode(data, image::ImageFormat::Jpeg);
});
