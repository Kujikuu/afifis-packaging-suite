//! MP4 film of the folding, in H.264 so that every phone and computer plays it.

use crate::render::Frame;
use openh264::encoder::{Encoder, EncoderConfig, FrameRate, FrameType, IntraFramePeriod, QpRange, RateControlMode, VuiConfig};
use openh264::formats::YUVBuffer;
use openh264::OpenH264API;

/// Ticks in a second of film.
const SECOND: u32 = 60_000;
/// How long the finished box stays at the end.
const HOLD: f64 = 1.5;

/// Makes the film. `frame` draws the picture for a moment between 0 and 1.
pub fn mp4(count: usize, fps: f64, mut frame: impl FnMut(f64) -> Frame) -> Result<Vec<u8>, String> {
    let config = EncoderConfig::new()
        .max_frame_rate(FrameRate::from_hz(fps as f32))
        .rate_control_mode(RateControlMode::Off)
        .qp(QpRange::new(20, 24))
        .skip_frames(false)
        .intra_frame_period(IntraFramePeriod::from_num_frames((fps * 2.0) as u32))
        .vui(VuiConfig::bt709());
    let mut encoder = Encoder::with_api_config(OpenH264API::from_source(), config).map_err(|e| e.to_string())?;
    let (mut data, mut frames) = (Vec::new(), Vec::new());
    let (mut head, mut size) = ([Vec::new(), Vec::new()], (0, 0));
    for i in 0..count {
        let picture = frame(i as f64 / (count - 1).max(1) as f64);
        // The format counts colours in blocks of two pixels.
        size = (picture.w & !1, picture.h & !1);
        let bits = encoder.encode(&to_yuv(&picture, size)).map_err(|e| e.to_string())?;
        let start = data.len();
        let key = matches!(bits.frame_type(), FrameType::IDR | FrameType::I);
        for unit in units(&bits.to_vec()) {
            match unit[0] & 31 {
                7 => head[0] = unit.to_vec(),
                8 => head[1] = unit.to_vec(),
                _ => {
                    data.extend((unit.len() as u32).to_be_bytes());
                    data.extend(unit);
                }
            }
        }
        let time = if i + 1 == count { HOLD } else { 1.0 / fps };
        frames.push(Sample { size: (data.len() - start) as u32, time: (time * f64::from(SECOND)) as u32, key });
    }
    if head.iter().any(Vec::is_empty) {
        return Err("The film has no pictures".into());
    }
    Ok(container(&data, &frames, &head, size))
}

struct Sample {
    size: u32,
    time: u32,
    key: bool,
}

/// Brightness for every pixel and colour for every four, as film formats want it.
fn to_yuv(f: &Frame, (w, h): (usize, usize)) -> YUVBuffer {
    let px = |x: usize, y: usize| {
        let i = (y * f.w + x) * 4;
        [0, 1, 2].map(|c| f64::from(f.rgba[i + c]))
    };
    let luma = |[r, g, b]: [f64; 3]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let mut out = Vec::with_capacity(w * h * 3 / 2);
    for y in 0..h {
        out.extend((0..w).map(|x| (16.5 + luma(px(x, y)) * 219.0 / 255.0) as u8));
    }
    for (channel, scale) in [(2, 1.8556), (0, 1.5748)] {
        for y in (0..h).step_by(2) {
            out.extend((0..w).step_by(2).map(|x| {
                let four = [px(x, y), px(x + 1, y), px(x, y + 1), px(x + 1, y + 1)];
                let c = [0, 1, 2].map(|c| four.iter().map(|p| p[c]).sum::<f64>() / 4.0);
                (128.5 + (c[channel] - luma(c)) / scale * 224.0 / 255.0) as u8
            }));
        }
    }
    YUVBuffer::from_vec(out, w, h)
}

/// Splits the encoder's stream at its start codes.
fn units(stream: &[u8]) -> Vec<&[u8]> {
    let mut starts: Vec<usize> = stream.windows(3).enumerate().filter(|w| w.1 == [0, 0, 1]).map(|w| w.0).collect();
    starts.push(stream.len() + 3);
    let cut = |w: &[usize]| {
        let unit = &stream[w[0] + 3..(w[1]).min(stream.len())];
        let end = unit.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
        &unit[..end]
    };
    starts.windows(2).map(cut).filter(|u| !u.is_empty()).collect()
}

/// A box of the MP4 file: length, four letters, content.
fn atom(name: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let len = 8 + parts.iter().map(|p| p.len()).sum::<usize>();
    let mut out = (len as u32).to_be_bytes().to_vec();
    out.extend(name);
    parts.iter().for_each(|p| out.extend(*p));
    out
}

/// Numbers of four bytes each.
fn words(list: impl IntoIterator<Item = u32>) -> Vec<u8> {
    list.into_iter().flat_map(u32::to_be_bytes).collect()
}

/// The MP4 file around the pictures. The index goes first, so web pages can start playing at once.
fn container(data: &[u8], frames: &[Sample], head: &[Vec<u8>; 2], (w, h): (usize, usize)) -> Vec<u8> {
    let n = frames.len() as u32;
    let length: u32 = frames.iter().map(|f| f.time).sum();
    let (w, h) = (w as u32, h as u32);
    let matrix = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];
    let start = atom(b"ftyp", &[b"isom", &words([512]), b"isomiso2avc1mp41"]);

    let mut avcc = vec![1, head[0][1], head[0][2], head[0][3], 0xff, 0xe1];
    for (i, h) in head.iter().enumerate() {
        if i == 1 {
            avcc.push(1);
        }
        avcc.extend((h.len() as u16).to_be_bytes());
        avcc.extend(h);
    }
    let mut look = words([0, 1, 0, 0, 0, 0, w << 16 | h, 72 << 16, 72 << 16, 0, 1 << 16]);
    look.resize(74, 0);
    look.extend([0, 24, 0xff, 0xff]);
    let entry = atom(b"avc1", &[&look, &atom(b"avcC", &[&avcc])]);

    // Runs of frames that last equally long.
    let mut runs: Vec<[u32; 2]> = Vec::new();
    for f in frames {
        match runs.last_mut().filter(|r| r[1] == f.time) {
            Some(r) => r[0] += 1,
            None => runs.push([1, f.time]),
        }
    }
    let keys: Vec<u32> = (1..).zip(frames).filter(|f| f.1.key).map(|f| f.0).collect();
    let index = |offset: u32| {
        let table = atom(
            b"stbl",
            &[
                &atom(b"stsd", &[&words([0, 1]), &entry]),
                &atom(b"stts", &[&words([0, runs.len() as u32]), &words(runs.iter().flatten().copied())]),
                &atom(b"stss", &[&words([0, keys.len() as u32]), &words(keys.iter().copied())]),
                &atom(b"stsc", &[&words([0, 1, 1, n, 1])]),
                &atom(b"stsz", &[&words([0, 0, n]), &words(frames.iter().map(|f| f.size))]),
                &atom(b"stco", &[&words([0, 1, offset])]),
            ],
        );
        let place = atom(b"dinf", &[&atom(b"dref", &[&words([0, 1]), &atom(b"url ", &[&words([1])])])]);
        let info = atom(b"minf", &[&atom(b"vmhd", &[&words([1, 0, 0])]), &place, &table]);
        let handler = atom(b"hdlr", &[&words([0, 0]), b"vide", &[0; 12], b"Video\0"]);
        let media = atom(b"mdia", &[&atom(b"mdhd", &[&words([0, 0, 0, SECOND, length, 0x55c4_0000])]), &handler, &info]);
        let track = atom(b"tkhd", &[&words([3, 0, 0, 1, 0, length, 0, 0, 0, 0]), &words(matrix), &words([w << 16, h << 16])]);
        let film = atom(b"mvhd", &[&words([0, 0, 0, SECOND, length, 0x1_0000, 0x100_0000, 0, 0]), &words(matrix), &[0; 24], &words([2])]);
        atom(b"moov", &[&film, &atom(b"trak", &[&track, &media])])
    };
    let offset = (start.len() + index(0).len() + 8) as u32;
    [start, index(offset), atom(b"mdat", &[data])].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square that moves over a grey ground.
    fn moving(k: f64) -> Frame {
        let (w, h) = (161, 90);
        let left = (k * 100.0) as usize;
        let inside = |i: usize| (left..left + 40).contains(&(i % w)) && (20..60).contains(&(i / w));
        Frame { w, h, rgba: (0..w * h).flat_map(|i| if inside(i) { [200, 60, 30, 255] } else { [240, 240, 244, 255] }).collect() }
    }

    #[test]
    fn a_film_can_be_read_back() {
        let film = mp4(20, 25.0, moving).unwrap();
        let find = |name: &[u8]| film.windows(4).position(|w| w == name).unwrap();
        let word = |at: usize| u32::from_be_bytes(film[at..at + 4].try_into().unwrap()) as usize;
        let (sizes, offset) = (find(b"stsz"), word(find(b"stco") + 12));
        assert_eq!((word(sizes + 12), &film[offset - 4..offset]), (20, &b"mdat"[..]));

        // Give every frame back to a decoder and look at the last one.
        let mut decoder = openh264::decoder::Decoder::new().unwrap();
        let avcc = find(b"avcC") + 4;
        let sps = u16::from_be_bytes([film[avcc + 6], film[avcc + 7]]) as usize;
        let pps_at = avcc + 8 + sps + 1;
        let pps = u16::from_be_bytes([film[pps_at], film[pps_at + 1]]) as usize;
        let mut stream = [&[0, 0, 0, 1], &film[avcc + 8..avcc + 8 + sps], &[0, 0, 0, 1], &film[pps_at + 2..pps_at + 2 + pps]].concat();
        let mut at = offset;
        let mut last = vec![0; 160 * 90 * 3];
        for i in 0..20 {
            let end = at + word(sizes + 16 + i * 4);
            while at < end {
                let len = word(at);
                stream.extend([0, 0, 0, 1]);
                stream.extend(&film[at + 4..at + 4 + len]);
                at += 4 + len;
            }
            let yuv = decoder.decode(&stream).unwrap().expect("a picture");
            yuv.write_rgb8(&mut last);
            stream.clear();
        }
        let px = |x: usize, y: usize| &last[(y * 160 + x) * 3..][..3];
        assert!(px(120, 40)[0] > 170 && px(120, 40)[2] < 80, "{:?}", px(120, 40));
        assert!(px(20, 40).iter().all(|v| *v > 220), "{:?}", px(20, 40));
    }
}
