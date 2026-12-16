//! The microphones on Windows (WASAPI, through cpal), and what the PC plays
//! (the same, opened on the output: WASAPI's loopback). A capture runs on its
//! own thread, which owns the stream; dropping the [`Capture`] ends the thread
//! and with it the stream, so the device is closed. No `unsafe` here.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use launcher_core::protocol::MicrophoneInfo;

use super::{Capture, Microphones, NO_MICROPHONE, Recording, audio};

/// The system's microphones.
pub struct CpalMicrophones;

fn info(device: &cpal::Device) -> Option<MicrophoneInfo> {
    let description = device.description().ok();
    let name = description.as_ref().map(|d| d.name().to_string()).unwrap_or_else(|| device.to_string());
    if name.is_empty() {
        return None;
    }
    let usb = description.as_ref().is_some_and(|d| d.interface_type() == cpal::InterfaceType::Usb)
        || launcher_core::voice::sounds_usb(&name);
    Some(MicrophoneInfo { id: name.clone(), name, usb })
}

impl Microphones for CpalMicrophones {
    fn list(&self) -> (Vec<MicrophoneInfo>, Option<String>) {
        let host = cpal::default_host();
        let default = host.default_input_device().and_then(|d| info(&d)).map(|m| m.id);
        let mut mics: Vec<MicrophoneInfo> =
            host.input_devices().map(|devices| devices.filter_map(|d| info(&d)).collect()).unwrap_or_default();
        mics.dedup_by(|a, b| a.id == b.id);
        (mics, default)
    }

    fn open(&self, id: &str) -> Result<Box<dyn Capture>, String> {
        let id = id.to_string();
        capture("voice-microphone", move || {
            let device = cpal::default_host()
                .input_devices()
                .map_err(|_| NO_MICROPHONE.to_string())?
                .find(|d| info(d).is_some_and(|m| m.id == id))
                .ok_or_else(|| NO_MICROPHONE.to_string())?;
            let config = device.default_input_config().map_err(|e| format!("The microphone cannot be used ({e})."))?;
            Ok((device, config))
        })
    }
}

/// What the PC plays now, whichever program plays it (the visualizer).
pub struct CpalPlayedSound;

impl crate::visualiser::PlayedSound for CpalPlayedSound {
    fn open(&self) -> Result<Box<dyn Capture>, String> {
        capture("visualizer-sound", || {
            let device = cpal::default_host().default_output_device().ok_or("there is no sound output")?;
            let config = device.default_output_config().map_err(|e| format!("the sound output: {e}"))?;
            Ok((device, config))
        })
    }
}

type Found = Result<(cpal::Device, cpal::SupportedStreamConfig), String>;

/// Opens what `find` finds, on a thread of its own.
fn capture(thread: &str, find: impl FnOnce() -> Found + Send + 'static) -> Result<Box<dyn Capture>, String> {
    let buffer = Arc::new(Mutex::new(Recording::default()));
    let (opened_tx, opened_rx) = channel::<Result<(), String>>();
    let (stop_tx, stop_rx) = channel::<()>();
    let shared = buffer.clone();
    std::thread::Builder::new()
        .name(thread.into())
        .spawn(move || run_stream(find, shared, &opened_tx, &stop_rx))
        .map_err(|e| format!("Tenfoot could not listen ({e})."))?;
    match opened_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => Ok(Box::new(CpalCapture { buffer, _stop: stop_tx })),
        Ok(Err(e)) => Err(e),
        Err(_) => Err("The microphone did not answer.".into()),
    }
}

/// Opens the stream, says whether it worked, and keeps it until told to stop
/// (or the capture is dropped, which closes the channel).
fn run_stream(
    find: impl FnOnce() -> Found,
    buffer: Arc<Mutex<Recording>>,
    opened: &Sender<Result<(), String>>,
    stop: &Receiver<()>,
) {
    let stream = match find().and_then(|(device, config)| open_stream(&device, &config, buffer)) {
        Ok(stream) => stream,
        Err(e) => {
            let _ = opened.send(Err(e));
            return;
        }
    };
    let _ = opened.send(Ok(()));
    // Blocks until the capture is dropped (the sender goes away).
    let _ = stop.recv();
    let _ = stream.pause();
    drop(stream);
}

fn open_stream(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    buffer: Arc<Mutex<Recording>>,
) -> Result<cpal::Stream, String> {
    let channels = usize::from(supported.channels()).max(1);
    let rate = supported.sample_rate();
    if let Ok(mut b) = buffer.lock() {
        b.rate = rate;
    }
    let config: cpal::StreamConfig = supported.config();
    let on_error = |e: cpal::Error| eprintln!("launcherd: sound capture: {e}");
    let push = move |mono: Vec<f32>| {
        if let Ok(mut b) = buffer.lock() {
            b.samples.extend_from_slice(&mono);
        }
    };
    let timeout = Some(Duration::from_secs(3));
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(
            config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| push(audio::to_mono(data, channels)),
            on_error,
            timeout,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            config,
            move |data: &[i16], _: &cpal::InputCallbackInfo| {
                let f: Vec<f32> = data.iter().map(|&s| f32::from(s) / 32768.0).collect();
                push(audio::to_mono(&f, channels));
            },
            on_error,
            timeout,
        ),
        cpal::SampleFormat::I32 => device.build_input_stream(
            config,
            move |data: &[i32], _: &cpal::InputCallbackInfo| {
                let f: Vec<f32> = data.iter().map(|&s| s as f32 / 2_147_483_648.0).collect();
                push(audio::to_mono(&f, channels));
            },
            on_error,
            timeout,
        ),
        other => return Err(format!("The microphone gives sound as {other:?}, which Tenfoot cannot read.")),
    }
    .map_err(|e| format!("The microphone could not be opened ({e})."))?;
    stream.play().map_err(|e| format!("The microphone could not be started ({e})."))?;
    Ok(stream)
}

struct CpalCapture {
    buffer: Arc<Mutex<Recording>>,
    /// Dropping it ends the stream's thread.
    _stop: Sender<()>,
}

impl Capture for CpalCapture {
    fn take(&mut self) -> Recording {
        match self.buffer.lock() {
            Ok(mut b) => Recording { rate: b.rate, samples: std::mem::take(&mut b.samples) },
            Err(_) => Recording::default(),
        }
    }
}
