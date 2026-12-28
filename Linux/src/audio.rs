use crate::config::AudioSource;
use crate::wav::resample_linear;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, Sample, SampleFormat, Stream, StreamConfig};
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

pub struct Capture {
    _streams: Vec<Stream>,
    _mixer: Option<JoinHandle<()>>,
    running: Arc<AtomicBool>,
    pub sample_rate: u32,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self._streams.clear();
        if let Some(handle) = self._mixer.take() {
            let _ = handle.join();
        }
    }
}

pub fn start_capture(
    source: AudioSource,
    tx: Sender<Vec<f32>>,
    running: Arc<AtomicBool>,
) -> Result<Capture, String> {
    match source {
        AudioSource::Microphone => start_one(CaptureKind::Microphone, tx, running),
        AudioSource::Desktop => start_one(CaptureKind::Desktop, tx, running),
        AudioSource::Both => start_both(tx, running),
    }
}

#[derive(Clone, Copy)]
enum CaptureKind {
    Microphone,
    Desktop,
}

fn start_one(
    kind: CaptureKind,
    tx: Sender<Vec<f32>>,
    running: Arc<AtomicBool>,
) -> Result<Capture, String> {
    let (stream, sample_rate) = open_stream(kind, tx, running.clone())?;
    stream
        .play()
        .map_err(|e| format!("Cannot start {}: {e}", kind.label()))?;
    Ok(Capture {
        _streams: vec![stream],
        _mixer: None,
        running,
        sample_rate,
    })
}

fn start_both(tx: Sender<Vec<f32>>, running: Arc<AtomicBool>) -> Result<Capture, String> {
    let (mic_tx, mic_rx) = unbounded();
    let (desk_tx, desk_rx) = unbounded();
    let (mic, mic_rate) = open_stream(CaptureKind::Microphone, mic_tx, running.clone())?;
    let (desk, desk_rate) = open_stream(CaptureKind::Desktop, desk_tx, running.clone())?;
    mic.play()
        .map_err(|e| format!("Cannot start microphone: {e}"))?;
    desk.play()
        .map_err(|e| format!("Cannot start desktop audio: {e}"))?;
    let mixer_running = running.clone();
    let mixer = thread::spawn(move || mix_streams(mic_rx, desk_rx, tx, mixer_running));
    Ok(Capture {
        _streams: vec![mic, desk],
        _mixer: Some(mixer),
        running,
        sample_rate: mic_rate.max(desk_rate),
    })
}

fn mix_streams(
    mic_rx: Receiver<Vec<f32>>,
    desk_rx: Receiver<Vec<f32>>,
    tx: Sender<Vec<f32>>,
    running: Arc<AtomicBool>,
) {
    let mut mic = VecDeque::new();
    let mut desk = VecDeque::new();
    while running.load(Ordering::Relaxed) {
        crossbeam_channel::select! {
            recv(mic_rx) -> msg => {
                if let Ok(chunk) = msg {
                    mic.extend(chunk);
                }
            }
            recv(desk_rx) -> msg => {
                if let Ok(chunk) = msg {
                    desk.extend(chunk);
                }
            }
            default(std::time::Duration::from_millis(20)) => {}
        }
        while !mic.is_empty() && !desk.is_empty() {
            let n = mic.len().min(desk.len());
            let mut mixed = Vec::with_capacity(n);
            for _ in 0..n {
                let sample = mic.pop_front().unwrap_or(0.0) + desk.pop_front().unwrap_or(0.0);
                mixed.push(sample.clamp(-1.0, 1.0));
            }
            let _ = tx.send(mixed);
        }
        if mic.len() > 16_000 * 2 {
            mic.drain(..mic.len() - 16_000);
        }
        if desk.len() > 16_000 * 2 {
            desk.drain(..desk.len() - 16_000);
        }
    }
}

fn open_stream(
    kind: CaptureKind,
    tx: Sender<Vec<f32>>,
    running: Arc<AtomicBool>,
) -> Result<(Stream, u32), String> {
    let host = cpal::default_host();
    let device = match kind {
        CaptureKind::Microphone => host
            .default_input_device()
            .ok_or_else(|| "No microphone found".to_string())?,
        CaptureKind::Desktop => find_desktop_device(&host)?,
    };
    let supported = device
        .default_input_config()
        .or_else(|_| device.default_output_config())
        .map_err(|e| format!("{} config: {e}", kind.label()))?;
    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let config: StreamConfig = supported.clone().into();
    let err_fn = move |e| eprintln!("{} stream error: {e}", kind.label());
    let stream = match supported.sample_format() {
        SampleFormat::F32 => {
            build_stream::<f32>(&device, &config, channels, sample_rate, tx, running, err_fn)?
        }
        SampleFormat::I16 => {
            build_stream::<i16>(&device, &config, channels, sample_rate, tx, running, err_fn)?
        }
        SampleFormat::U16 => {
            build_stream::<u16>(&device, &config, channels, sample_rate, tx, running, err_fn)?
        }
        SampleFormat::I32 => {
            build_stream::<i32>(&device, &config, channels, sample_rate, tx, running, err_fn)?
        }
        other => {
            return Err(format!(
                "Unsupported {} sample format: {other:?}",
                kind.label()
            ))
        }
    };
    Ok((stream, sample_rate))
}

fn find_desktop_device(host: &cpal::Host) -> Result<Device, String> {
    if let Ok(devices) = host.input_devices() {
        for device in devices {
            let name = device.name().unwrap_or_default().to_lowercase();
            if name.contains("monitor")
                || name.contains("loopback")
                || name.contains("stereo mix")
                || name.contains("what u hear")
            {
                return Ok(device);
            }
        }
    }
    if let Some(device) = host.default_output_device() {
        if device.default_input_config().is_ok() || device.default_output_config().is_ok() {
            return Ok(device);
        }
    }
    Err("No desktop audio device found. A monitor or loopback source is required.".into())
}

impl CaptureKind {
    fn label(self) -> &'static str {
        match self {
            CaptureKind::Microphone => "microphone",
            CaptureKind::Desktop => "desktop audio",
        }
    }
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
        .map_err(|e| format!("Cannot open audio device: {e}"))
}
