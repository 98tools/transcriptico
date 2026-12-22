use crate::wav::resample_linear;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat, Stream, StreamConfig};
use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct Capture {
    _stream: Stream,
    pub sample_rate: u32,
}

pub fn start_capture(tx: Sender<Vec<f32>>, running: Arc<AtomicBool>) -> Result<Capture, String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "No microphone found".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|e| format!("Microphone config: {e}"))?;
    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let config: StreamConfig = supported.clone().into();
    let err_fn = |e| eprintln!("audio stream error: {e}");

    let stream = match supported.sample_format() {
        SampleFormat::F32 => build_stream::<f32>(&device, &config, channels, sample_rate, tx, running, err_fn)?,
        SampleFormat::I16 => build_stream::<i16>(&device, &config, channels, sample_rate, tx, running, err_fn)?,
        SampleFormat::U16 => build_stream::<u16>(&device, &config, channels, sample_rate, tx, running, err_fn)?,
        other => return Err(format!("Unsupported microphone sample format: {other:?}")),
    };
    stream.play().map_err(|e| format!("Cannot start microphone: {e}"))?;
    Ok(Capture {
        _stream: stream,
        sample_rate,
    })
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    sample_rate: u32,
    tx: Sender<Vec<f32>>,
    running: Arc<AtomicBool>,
    err_fn: impl FnMut(cpal::StreamError) + Send + 'static,
) -> Result<Stream, String>
where
    T: Sample + cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                if !running.load(Ordering::Relaxed) {
                    return;
                }
                let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                for frame in data.chunks(channels.max(1)) {
                    let mut acc = 0.0f32;
                    for s in frame {
                        acc += (*s).to_sample::<f32>();
                    }
                    mono.push(acc / channels.max(1) as f32);
                }
                let pcm = if sample_rate == 16_000 {
                    mono
                } else {
                    resample_linear(&mono, sample_rate, 16_000)
                };
                let _ = tx.send(pcm);
            },
            err_fn,
            None,
        )
        .map_err(|e| format!("Cannot open microphone: {e}"))
}
