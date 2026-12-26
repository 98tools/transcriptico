use std::io::Cursor;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub fn decode_to_16k_mono(bytes: &[u8], filename: Option<&str>) -> Result<Vec<f32>, String> {
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        if let Ok(pcm) = load_wav_16k_mono(bytes) {
            return Ok(pcm);
        }
    }
    decode_symphonia(bytes, filename)
}

pub fn pcm16le_to_f32(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
        .collect()
}

fn load_wav_16k_mono(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let mut offset = 12usize;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut format = 0u16;
    let mut data: &[u8] = &[];

    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        offset += 8;
        if offset + size > bytes.len() {
            break;
        }
        let chunk = &bytes[offset..offset + size];
        if id == b"fmt " && chunk.len() >= 16 {
            format = u16::from_le_bytes(chunk[0..2].try_into().unwrap());
            channels = u16::from_le_bytes(chunk[2..4].try_into().unwrap());
            sample_rate = u32::from_le_bytes(chunk[4..8].try_into().unwrap());
            bits = u16::from_le_bytes(chunk[14..16].try_into().unwrap());
        } else if id == b"data" {
            data = chunk;
            break;
        }
        offset += size + (size % 2);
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

fn decode_symphonia(bytes: &[u8], filename: Option<&str>) -> Result<Vec<f32>, String> {
    let cursor = Cursor::new(bytes.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let mut hint = Hint::new();
    if let Some(name) = filename {
        if let Some(ext) = name.rsplit('.').next() {
            hint.with_extension(ext);
        }
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("unsupported audio file: {e}"))?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "audio file has no track".to_string())?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("could not decode audio: {e}"))?;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(16_000);
    let mut mono = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(_) => continue,
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        let samples = buf.samples();
        for frame in samples.chunks(channels) {
            let sum: f32 = frame.iter().copied().sum();
            mono.push(sum / channels as f32);
        }
    }

    if mono.is_empty() {
        return Err("audio file contained no samples".into());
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
