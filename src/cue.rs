//! Short click tones played when microphones go live or mute.
//!
//! The tones are synthesised once at startup (no sound files), and played on a
//! background thread as a separate playback stream on the default sink with
//! `media.role=event`, so volume mixers and stream routing treat them like UI
//! sounds. A cue that arrives while the previous one is still playing is
//! dropped: the channel has room for one pending cue.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use pulse::context::{Context, FlagSet as ContextFlagSet, State as ContextState};
use pulse::def::BufferAttr;
use pulse::mainloop::standard::{IterateResult, Mainloop};
use pulse::proplist::Proplist;
use pulse::sample::{Format, Spec};
use pulse::stream::{FlagSet as StreamFlagSet, SeekMode, State as StreamState, Stream};

/// Sample rate of the generated tones.
pub const SAMPLE_RATE: u32 = 48_000;
/// Length of a cue.
pub const DURATION_MS: u32 = 40;
/// Tone used when microphones go live.
pub const LIVE_HZ: f64 = 880.0;
/// Lower tone used when microphones mute.
pub const MUTE_HZ: f64 = 520.0;
/// Peak level, quiet enough to sit under speech.
pub const PEAK_DBFS: f64 = -18.0;

/// How long a cue may take from stream creation to playback.
const PLAY_TIMEOUT: Duration = Duration::from_secs(2);
/// Poll interval while pumping the cue main loop.
const POLL: Duration = Duration::from_millis(2);

/// Which cue to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    Live,
    Mute,
}

/// Handle used by the engine. Sending never blocks.
#[derive(Clone)]
pub struct CueHandle {
    tx: SyncSender<Cue>,
    volume: Arc<AtomicU8>,
}

impl CueHandle {
    /// Start the playback thread. It connects to the audio server lazily.
    pub fn spawn(volume: u8) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        let shared = Arc::new(AtomicU8::new(volume.min(100)));
        let thread_volume = shared.clone();
        thread::Builder::new()
            .name("holdmic-cue".into())
            .spawn(move || run(rx, thread_volume))
            .ok();
        Self { tx, volume: shared }
    }

    /// Cue volume in percent.
    pub fn set_volume(&self, volume: u8) {
        self.volume.store(volume.min(100), Ordering::Relaxed);
    }

    /// Queue a cue; dropped when one is still pending.
    pub fn play(&self, cue: Cue) {
        let _ = self.tx.try_send(cue);
    }
}

/// Number of samples in a cue.
pub fn frames() -> usize {
    (u64::from(SAMPLE_RATE) * u64::from(DURATION_MS) / 1000) as usize
}

/// Synthesise one cue: a sine with a fast attack and a smooth decay, scaled so
/// the loudest sample sits at [`PEAK_DBFS`].
pub fn tone(freq_hz: f64) -> Vec<i16> {
    let frames = frames();
    let target = 10f64.powf(PEAK_DBFS / 20.0);
    let attack_seconds = 0.002;
    let mut raw = Vec::with_capacity(frames);
    let mut peak = 0.0_f64;
    for index in 0..frames {
        let t = index as f64 / f64::from(SAMPLE_RATE);
        let progress = index as f64 / (frames.saturating_sub(1)).max(1) as f64;
        let attack = (t / attack_seconds).min(1.0);
        let decay = (1.0 - progress).powi(2);
        let value = (std::f64::consts::TAU * freq_hz * t).sin() * attack * decay;
        peak = peak.max(value.abs());
        raw.push(value);
    }
    let scale = if peak > 0.0 { target / peak } else { 0.0 };
    raw.into_iter()
        .map(|value| (value * scale * f64::from(i16::MAX)).round() as i16)
        .collect()
}

fn run(rx: Receiver<Cue>, volume: Arc<AtomicU8>) {
    let tones = [tone(LIVE_HZ), tone(MUTE_HZ)];
    let mut connection: Option<(Mainloop, Context)> = None;

    while let Ok(cue) = rx.recv() {
        if connection.is_none() {
            connection = connect().ok();
        }
        let Some((mainloop, context)) = connection.as_mut() else {
            continue;
        };
        let samples: Vec<i16> = tones[match cue {
            Cue::Live => 0,
            Cue::Mute => 1,
        }]
        .iter()
        .map(|sample| {
            (i32::from(*sample) * i32::from(volume.load(Ordering::Relaxed)) / 100) as i16
        })
        .collect();
        if play(mainloop, context, &samples).is_err() {
            // Reconnect on the next cue.
            connection = None;
        }
    }
}

fn connect() -> Result<(Mainloop, Context), String> {
    let mut mainloop = Mainloop::new().ok_or("cannot create the cue main loop")?;
    let mut context =
        Context::new(&mainloop, "HoldMic cues").ok_or("cannot create the cue context")?;
    context
        .connect(None, ContextFlagSet::NOFLAGS, None)
        .map_err(|err| format!("cannot connect to the audio server for cues: {err}"))?;
    let deadline = Instant::now() + PLAY_TIMEOUT;
    loop {
        pump(&mut mainloop)?;
        match context.get_state() {
            ContextState::Ready => return Ok((mainloop, context)),
            ContextState::Failed | ContextState::Terminated => {
                return Err("the cue context failed".to_string())
            }
            _ => {}
        }
        if Instant::now() >= deadline {
            return Err("timed out connecting the cue stream".to_string());
        }
    }
}

fn play(mainloop: &mut Mainloop, context: &mut Context, samples: &[i16]) -> Result<(), String> {
    let spec = Spec {
        format: Format::S16le,
        channels: 1,
        rate: SAMPLE_RATE,
    };
    let mut proplist = Proplist::new().ok_or("cannot create the cue property list")?;
    proplist
        .set_str("media.role", "event")
        .map_err(|_| "cannot set media.role on the cue stream".to_string())?;
    let mut stream = Stream::new_with_proplist(context, "HoldMic cue", &spec, None, &mut proplist)
        .ok_or("cannot create the cue stream")?;

    let bytes: Vec<u8> = samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let attr = BufferAttr {
        maxlength: u32::MAX,
        tlength: bytes.len().saturating_mul(2) as u32,
        prebuf: u32::MAX,
        minreq: u32::MAX,
        fragsize: u32::MAX,
    };
    stream
        .connect_playback(None, Some(&attr), StreamFlagSet::NOFLAGS, None, None)
        .map_err(|err| format!("cannot start the cue stream: {err}"))?;

    let deadline = Instant::now() + PLAY_TIMEOUT;
    loop {
        match stream.get_state() {
            StreamState::Ready => break,
            StreamState::Failed | StreamState::Terminated => {
                return Err("the cue stream failed".to_string())
            }
            _ => {}
        }
        if Instant::now() >= deadline {
            let _ = stream.disconnect();
            return Err("timed out starting the cue stream".to_string());
        }
        pump(mainloop)?;
    }

    stream
        .write_copy(&bytes, 0, SeekMode::Relative)
        .map_err(|err| format!("cannot write the cue: {err}"))?;

    let done = Arc::new(AtomicBool::new(false));
    {
        let done = done.clone();
        let _drain = stream.drain(Some(Box::new(move |_success| {
            done.store(true, Ordering::SeqCst);
        })));
    }
    while !done.load(Ordering::SeqCst) {
        if Instant::now() >= deadline {
            break;
        }
        pump(mainloop)?;
    }
    let _ = stream.disconnect();
    Ok(())
}

fn pump(mainloop: &mut Mainloop) -> Result<(), String> {
    match mainloop.iterate(false) {
        IterateResult::Success(_) => {
            thread::sleep(POLL);
            Ok(())
        }
        IterateResult::Quit(_) => Err("the cue main loop quit".to_string()),
        IterateResult::Err(err) => Err(format!("cue main loop error: {err}")),
    }
}
