use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub fn load_wav_16k_mono(path: &Path) -> Result<Vec<f32>, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut hdr = [0u8; 12];
    f.read_exact(&mut hdr).map_err(|e| e.to_string())?;
    if &hdr[0..4] != b"RIFF" || &hdr[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }

    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut format = 0u16;
    let mut data = Vec::new();

    loop {
        let mut chunk = [0u8; 8];
        if f.read_exact(&mut chunk).is_err() {
            break;
        }
        let id = &chunk[0..4];
        let size = u32::from_le_bytes(chunk[4..8].try_into().unwrap()) as u64;
        if id == b"fmt " {
            let mut fmt = vec![0u8; size as usize];
            f.read_exact(&mut fmt).map_err(|e| e.to_string())?;
            format = u16::from_le_bytes(fmt[0..2].try_into().unwrap());
            channels = u16::from_le_bytes(fmt[2..4].try_into().unwrap());
            sample_rate = u32::from_le_bytes(fmt[4..8].try_into().unwrap());
            bits = u16::from_le_bytes(fmt[14..16].try_into().unwrap());
        } else if id == b"data" {
            data.resize(size as usize, 0);
            f.read_exact(&mut data).map_err(|e| e.to_string())?;
            break;
        } else {
            f.seek(SeekFrom::Current(size as i64))
                .map_err(|e| e.to_string())?;
        }
        if size % 2 == 1 {
            let _ = f.seek(SeekFrom::Current(1));
        }
    }

    if data.is_empty() || channels == 0 {
        return Err("WAV has no audio data".into());
    }
    if format != 1 && format != 3 {
        return Err(format!("unsupported WAV format {format}"));
    }

    let mut mono = Vec::new();
    match (format, bits) {
        (1, 16) => {
            for frame in data.chunks_exact(2 * channels as usize) {
                let mut acc = 0.0f32;
                for c in 0..channels as usize {
                    let s = i16::from_le_bytes(frame[c * 2..c * 2 + 2].try_into().unwrap());
                    acc += s as f32 / 32768.0;
                }
                mono.push(acc / channels as f32);
            }
        }
        (3, 32) => {
            for frame in data.chunks_exact(4 * channels as usize) {
                let mut acc = 0.0f32;
                for c in 0..channels as usize {
                    acc += f32::from_le_bytes(frame[c * 4..c * 4 + 4].try_into().unwrap());
                }
                mono.push(acc / channels as f32);
            }
        }
        _ => return Err(format!("unsupported WAV encoding format={format} bits={bits}")),
    }

    if sample_rate == 16_000 {
        Ok(mono)
    } else {
        Ok(resample_linear(&mono, sample_rate, 16_000))
    }
}

pub fn resample_linear(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let out_len = ((input.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src = i as f64 * ratio;
        let i0 = src.floor() as usize;
        let i1 = (i0 + 1).min(input.len() - 1);
        let t = (src - i0 as f64) as f32;
        out.push(input[i0] * (1.0 - t) + input[i1] * t);
    }
    out
}
