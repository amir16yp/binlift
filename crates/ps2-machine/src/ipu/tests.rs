use super::*;
use std::process::Command;

/// Feed an IPU from `bytes`.
fn feeder(bytes: &[u8]) -> impl FnMut() -> Option<[u64; 2]> + '_ {
    let mut chunks = bytes.chunks(16);
    move || {
        let mut quad = [0; 16];
        let chunk = chunks.next()?;
        quad[..chunk.len()].copy_from_slice(chunk);
        Some(std::array::from_fn(|n| u64::from_le_bytes(quad[8 * n..8 * n + 8].try_into().unwrap())))
    }
}

#[rustfmt::skip]
const MATRIX: [u8; 64] = [
    8, 16, 19, 22, 26, 27, 29, 34, 16, 16, 22, 24, 27, 29, 34, 37, 19, 22, 26, 27, 29, 34, 34, 38,
    22, 22, 26, 27, 29, 34, 37, 40, 22, 26, 27, 29, 32, 35, 40, 48, 26, 27, 29, 32, 35, 40, 48, 58,
    26, 27, 29, 34, 38, 46, 56, 69, 27, 29, 35, 38, 46, 56, 69, 83,
];

/// Encode a few intra pictures with `ffmpeg`, decode them as a program would,
/// and compare with what `ffmpeg` decodes. Skipped without it.
fn against_ffmpeg(name: &str, options: &[&str], control: u32, field_choice: bool) {
    let (width, height, frames) = (96, 64, 3);
    let dir = std::env::temp_dir().join(format!("ipu-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (video, raw) = (dir.join("v.m2v"), dir.join("v.yuv"));
    let source = format!("testsrc2=size={width}x{height}:rate=25");
    if Command::new("ffmpeg").arg("-version").output().is_err() {
        eprintln!("skipped: needs ffmpeg");
        return;
    }
    let encoded = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i", &source, "-frames:v", "3", "-pix_fmt", "yuv420p"])
        .args(["-c:v", "mpeg2video", "-g", "1", "-qscale:v", "3"])
        .args(options)
        .args(["-f", "mpeg2video"])
        .arg(&video)
        .status();
    assert!(encoded.unwrap().success(), "ffmpeg cannot encode with these options");
    let decoded = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-i"])
        .arg(&video)
        .args(["-f", "rawvideo", "-pix_fmt", "yuv420p"])
        .arg(&raw)
        .status();
    assert!(decoded.unwrap().success());
    let (video, raw) = (std::fs::read(video).unwrap(), std::fs::read(raw).unwrap());

    let size = width * height * 3 / 2;
    let columns = width / 16;
    let mut ipu = Ipu::new();
    let (mut picture, mut macroblocks) = (0, 0);
    let mut worst = 0;
    for start in 0..video.len().saturating_sub(4) {
        let [0, 0, 1, code] = video[start..start + 4] else { continue };
        if code == 0 {
            picture += 1;
        }
        if !(1..=0xaf).contains(&code) {
            continue;
        }
        ipu.write_control(1 << 30);
        // The matrix that MPEG has unless a stream brings its own, given in
        // zigzag order.
        let matrix: Vec<u8> = SCANS[0].iter().map(|&at| MATRIX[at as usize]).collect();
        assert!(ipu.command(5 << 28, &mut feeder(&matrix)));
        ipu.command(0, &mut || None);
        let mut source = feeder(&video[start + 4..]);
        // Picture type I.
        ipu.write_control(control | 1 << 24);
        let done = |ipu: &mut Ipu, v: u32, source: &mut Source| {
            assert!(ipu.command(v, source), "command {v:#x} ran out of input");
            assert!(!ipu.error, "command {v:#x} failed");
            ipu.result
        };
        // The quantiser scale, and the bit that says nothing else follows.
        let scale = done(&mut ipu, 4 << 28, &mut source) >> 27;
        let mut skip = 6;
        let mut scale = scale;
        let mut column = -1i32;
        loop {
            column += done(&mut ipu, 3 << 28 | skip, &mut source) as i32 & 0xffff;
            let kind = done(&mut ipu, 3 << 28 | 1 << 26, &mut source) & 0xffff;
            if kind & 16 != 0 {
                scale = done(&mut ipu, 4 << 28, &mut source) >> 27;
                done(&mut ipu, 4 << 28 | 5, &mut source);
            }
            let reset = (skip == 6) as u32;
            // Whether the blocks hold fields, for pictures that may choose.
            let mut fields = 0;
            if field_choice {
                done(&mut ipu, 4 << 28, &mut source);
                fields = ipu.result >> 31;
                done(&mut ipu, 4 << 28 | 1, &mut source);
            }
            done(&mut ipu, 2 << 28 | 1 << 27 | reset << 26 | fields << 25 | scale << 16, &mut source);
            skip = 0;
            let values: Vec<i16> =
                ipu.output.drain(..).flatten().flat_map(|w| (0..4).map(move |n| (w >> (16 * n)) as i16)).collect();
            assert_eq!(values.len(), 384);
            let (row, x0) = (code as usize - 1, column as usize);
            let frame = &raw[(picture - 1) * size..][..size];
            for (n, &v) in values.iter().enumerate() {
                let expected = if n < 256 {
                    frame[(16 * row + n / 16) * width + 16 * x0 + n % 16]
                } else {
                    let (plane, k) = ((n - 256) / 64, (n - 256) % 64);
                    let at = width * height + plane * width * height / 4;
                    frame[at + (8 * row + k / 8) * width / 2 + 8 * x0 + k % 8]
                };
                worst = worst.max((v - expected as i16).abs());
            }
            macroblocks += 1;
            if column as usize == columns - 1 || ipu.start_code {
                break;
            }
        }
    }
    assert_eq!((picture, macroblocks), (frames, frames * columns * height / 16));
    // Inverse transforms may round differently.
    assert!(worst <= 2, "off by {worst}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn macroblocks_of_the_usual_kind() {
    against_ffmpeg("usual", &[], 0, false);
}

/// The second coefficient table, the alternate scan, the other quantiser
/// scale and finer DC coefficients.
#[test]
fn macroblocks_with_the_other_choices() {
    let options = ["-intra_vlc", "1", "-alternate_scan", "1", "-non_linear_quant", "1", "-qmax", "28", "-dc", "10"];
    against_ffmpeg("other", &options, 1 << 21 | 1 << 20 | 1 << 22 | 2 << 16, true);
}

#[test]
fn every_code_is_found() {
    for table in [tables::dct_zero(), tables::dct_one(), tables::block_pattern(), tables::address_increment()] {
        assert!(table.find(0x8000_0000).is_some());
    }
}

#[test]
fn card_converts_colours_as_the_processor_does() {
    let mut card = match Rasterizer::new(include_str!("../ipu.wgsl")) {
        Ok(card) => card,
        Err(e) => {
            assert!(Rasterizer::adapter().is_none(), "the shader does not load: {e}");
            return;
        }
    };
    let input: Vec<u8> = (0..384 * 40u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let thresholds = [40, 120];
    let expected: Vec<u32> = input.chunks_exact(384).flat_map(|m| colours(m.try_into().unwrap(), thresholds)).collect();
    assert_eq!(convert_on_card(&mut card, &input, thresholds), expected);
}

#[test]
fn card_transforms_as_the_processor_does() {
    let mut card = match Rasterizer::new(include_str!("../ipu.wgsl")) {
        Ok(card) => card,
        Err(e) => {
            assert!(Rasterizer::adapter().is_none(), "the shader does not load: {e}");
            return;
        }
    };
    // A few coefficients in each block, as pictures have, in frames and fields.
    let slice: Vec<Coded> = (0..40u32)
        .map(|n| {
            let mut coefficients = [0; 384];
            for (block, values) in coefficients.chunks_exact_mut(64).enumerate() {
                let seed = (n * 6 + block as u32).wrapping_mul(2_654_435_761);
                values[0] = 200 + (seed >> 22) as i32;
                for k in 0..6 {
                    let at = (seed >> (4 * k)) as usize % 64;
                    values[at.max(1)] = (seed.rotate_left(5 * k) % 301) as i32 - 150;
                }
            }
            Coded { coefficients, intra: true, interlaced: n % 3 == 0 }
        })
        .collect();
    let thresholds = [40, 120];
    let (expected, got) = (decode(&slice, thresholds), decode_on_card(&mut card, &slice, thresholds));
    assert_eq!(expected.len(), got.len());
    // Sums of floats may round the other way.
    for (n, (a, b)) in expected.iter().zip(&got).enumerate() {
        let close = a.to_le_bytes()[..3].iter().zip(&b.to_le_bytes()[..3]).all(|(&a, &b)| a.abs_diff(b) <= 2);
        assert!(close, "pixel {n}: {a:08x} and {b:08x}");
    }
}
