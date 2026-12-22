//! Regenerate original material samples with cargo run --example make_maps.
use image::{Rgb, RgbImage, codecs::hdr::HdrEncoder};
use std::{
    f32::consts::{PI, TAU},
    fs::File,
    path::Path,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/playground/assets");
    let mut color = RgbImage::new(256, 256);
    let mut normal = color.clone();
    let mut orm = color.clone();
    let mut glow = color.clone();
    for y in 0..256 {
        for x in 0..256 {
            let (u, v) = (x as f32 / 256., y as f32 / 256.);
            let band = (u + v).fract();
            let seam = !(0.016..0.984).contains(&band);
            let silk = (TAU * 16. * (u - v)).sin();
            let stripe = (0.17..0.30).contains(&band);
            let rgb = if seam {
                [18, 31, 51]
            } else if stripe {
                [245, 159, 57]
            } else if band < 0.17 {
                [246, 226, 173]
            } else {
                [17, 133, 159]
            };
            let stamp = (x % 64 > 26 && x % 64 < 38) && (y % 64 > 26 && y % 64 < 38);
            color.put_pixel(x, y, Rgb(rgb));
            normal.put_pixel(
                x,
                y,
                Rgb([(128. + 38. * silk) as u8, (128. - 38. * silk) as u8, 248]),
            );
            orm.put_pixel(
                x,
                y,
                Rgb([
                    255,
                    if stripe { 55 } else { 186 },
                    if seam { 0 } else { 230 },
                ]),
            );
            glow.put_pixel(x, y, Rgb(if stamp { [255, 146, 14] } else { [0, 0, 0] }));
        }
    }
    for (name, image) in [
        ("weave", color),
        ("weave-normal", normal),
        ("weave-orm", orm),
        ("weave-glow", glow),
    ] {
        image.save(root.join(format!("{name}.png")))?;
    }
    let mut pixels = Vec::new();
    for y in 0..256 {
        for x in 0..512 {
            let lon = (x as f32 / 512. - 0.5) * TAU;
            let lat = (0.5 - y as f32 / 256.) * PI;
            let panel = |az: f32, el: f32, w: f32, h: f32| {
                let dx = (lon - az).sin().atan2((lon - az).cos()) / w;
                (-(dx.powi(6) + ((lat - el) / h).powi(6))).exp()
            };
            let key = panel(0.38, 0.76, 0.72, 0.23) * 6.2;
            let rim = panel(2.35, 0.24, 0.16, 0.76) * 3.8;
            let strip = panel(-1.4, 0.56, 0.82, 0.07) * 2.4;
            let sky = 0.07 + 0.06 * lat.sin() + 0.10 * (-(lat * 5.).powi(2)).exp();
            pixels.push(Rgb([
                sky * 0.44 + key + rim + strip * 0.3,
                sky * 0.75 + key * 0.91 + rim * 0.43 + strip * 0.7,
                sky * 1.2 + key * 0.75 + rim * 0.12 + strip,
            ]));
        }
    }
    HdrEncoder::new(File::create(root.join("softbox.hdr"))?).encode(&pixels, 512, 256)?;
    Ok(())
}
