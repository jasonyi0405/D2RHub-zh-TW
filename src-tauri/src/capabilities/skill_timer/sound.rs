//! Plays the reminder of a skill. Different skills sound at the same time; a
//! skill that is due again starts over.

use super::catalog;
use super::settings::{Skill, OWN_SOUND};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use windows::Win32::Media::Audio::{
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
    waveOutWrite, CALLBACK_NULL, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER,
};

const WHDR_DONE: u32 = 1;
/// A reminder, not a song.
const LONGEST_SECONDS: usize = 30;
const LARGEST_FILE: u64 = 32 * 1024 * 1024;
const POLL: Duration = Duration::from_millis(15);

/// Which recording, and how loud from 0 to 100.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reminder {
    pub sound: u32,
    pub file: String,
    pub volume: u32,
}

impl Reminder {
    pub(super) fn of(skill: &Skill) -> Option<Self> {
        (skill.sound > 0).then(|| Self {
            sound: skill.sound,
            file: skill.sound_file.clone(),
            volume: skill.volume,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Recording {
    channels: u16,
    rate: u32,
    samples: Vec<i16>,
}

/// Why a file of the user cannot be used. The page words it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SoundProblem {
    Missing,
    TooLarge,
    NotWave,
}

impl SoundProblem {
    fn describe(self) -> &'static str {
        match self {
            Self::Missing => "找不到提醒音文件",
            Self::TooLarge => "提醒音文件太大",
            Self::NotWave => "提醒音不是能播放的 WAV 文件",
        }
    }
}

fn decode(bytes: &[u8], volume: u32) -> Result<Recording, SoundProblem> {
    let bad = |_| SoundProblem::NotWave;
    let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes)).map_err(bad)?;
    let format = reader.spec();
    if !(1..=2).contains(&format.channels) || !(4_000..=192_000).contains(&format.sample_rate) {
        return Err(SoundProblem::NotWave);
    }
    let most = LONGEST_SECONDS * format.sample_rate as usize * usize::from(format.channels);
    let loudness = volume.min(100) as f32 / 100.0 * f32::from(i16::MAX);
    let quieter = |value: f32| (value.clamp(-1.0, 1.0) * loudness) as i16;
    let samples: Result<Vec<i16>, _> = match format.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .take(most)
            .map(|sample| sample.map(quieter))
            .collect(),
        hound::SampleFormat::Int => {
            let full = (1u64 << (format.bits_per_sample.clamp(1, 32) - 1)) as f32;
            reader
                .samples::<i32>()
                .take(most)
                .map(|sample| sample.map(|value| quieter(value as f32 / full)))
                .collect()
        }
    };
    let samples = samples.map_err(bad)?;
    if samples.is_empty() {
        return Err(SoundProblem::NotWave);
    }
    Ok(Recording {
        channels: format.channels,
        rate: format.sample_rate,
        samples,
    })
}

fn read_own(file: &str) -> Result<Vec<u8>, SoundProblem> {
    let path = Path::new(file);
    let metadata = std::fs::metadata(path).map_err(|_| SoundProblem::Missing)?;
    if !path.is_absolute() || !metadata.is_file() {
        return Err(SoundProblem::Missing);
    }
    if metadata.len() > LARGEST_FILE {
        return Err(SoundProblem::TooLarge);
    }
    std::fs::read(path).map_err(|_| SoundProblem::Missing)
}

pub(crate) fn check_file(file: &str) -> Option<SoundProblem> {
    read_own(file).and_then(|bytes| decode(&bytes, 100)).err()
}

fn load(reminder: &Reminder) -> Result<Recording, SoundProblem> {
    if reminder.sound == OWN_SOUND {
        return decode(&read_own(&reminder.file)?, reminder.volume);
    }
    let bytes = catalog::sound(reminder.sound).ok_or(SoundProblem::Missing)?;
    decode(bytes, reminder.volume)
}

struct Playing {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// Silences everything it still plays when dropped.
#[derive(Default)]
pub(crate) struct Player {
    playing: HashMap<String, Playing>,
    /// Told to stop, but their device is not closed yet.
    ending: Vec<Playing>,
}

impl Player {
    pub(crate) fn play(&mut self, key: &str, reminder: Reminder) {
        self.ending.retain(|it| !it.thread.is_finished());
        self.playing.retain(|_, it| !it.thread.is_finished());
        if let Some(before) = self.playing.remove(key) {
            before.stop.store(true, Ordering::Release);
            self.ending.push(before);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let thread = std::thread::Builder::new()
            .name("skill-timer-sound".to_string())
            .spawn(move || {
                let played = load(&reminder)
                    .map_err(|problem| problem.describe().to_string())
                    .and_then(|recording| play(recording, &signal));
                if let Err(error) = played {
                    super::log("WARN", &format!("播放提醒音失败：{error}"));
                }
            });
        match thread {
            Ok(thread) => {
                self.playing
                    .insert(key.to_string(), Playing { stop, thread });
            }
            Err(error) => super::log("ERROR", &format!("创建提醒音线程失败：{error}")),
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let all: Vec<Playing> = self
            .playing
            .drain()
            .map(|(_, it)| it)
            .chain(self.ending.drain(..))
            .collect();
        for it in &all {
            it.stop.store(true, Ordering::Release);
        }
        for it in all {
            let _ = it.thread.join();
        }
    }
}

struct Device(HWAVEOUT);

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.0);
            waveOutClose(self.0);
        }
    }
}

fn play(recording: Recording, stop: &AtomicBool) -> Result<(), String> {
    let block = recording.channels * 2;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: recording.channels,
        nSamplesPerSec: recording.rate,
        nAvgBytesPerSec: recording.rate * u32::from(block),
        nBlockAlign: block,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let checked = |what: &str, result: u32| match result {
        0 => Ok(()),
        code => Err(format!("{what} {code}")),
    };
    let frames = recording.samples.len() / usize::from(recording.channels);
    let length = Duration::from_secs_f64(frames as f64 / f64::from(recording.rate));
    let mut samples = recording.samples;
    let mut header = WAVEHDR {
        lpData: windows::core::PSTR(samples.as_mut_ptr().cast()),
        dwBufferLength: (samples.len() * 2) as u32,
        ..Default::default()
    };
    let size = std::mem::size_of::<WAVEHDR>() as u32;
    unsafe {
        let mut handle = HWAVEOUT::default();
        checked(
            "waveOutOpen",
            waveOutOpen(Some(&mut handle), WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL),
        )?;
        let device = Device(handle);
        checked(
            "waveOutPrepareHeader",
            waveOutPrepareHeader(device.0, &mut header, size),
        )?;
        let written = checked("waveOutWrite", waveOutWrite(device.0, &mut header, size));
        // The device writes to the header; a stuck one must not hold us here.
        let started = std::time::Instant::now();
        while written.is_ok()
            && !stop.load(Ordering::Acquire)
            && started.elapsed() < length + Duration::from_secs(2)
            && std::ptr::read_volatile(&raw const header.dwFlags) & WHDR_DONE == 0
        {
            std::thread::sleep(POLL);
        }
        waveOutReset(device.0);
        waveOutUnprepareHeader(device.0, &mut header, size);
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(format: hound::WavSpec, samples: &[f32]) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut bytes, format).unwrap();
        for sample in samples {
            match format.sample_format {
                hound::SampleFormat::Float => writer.write_sample(*sample).unwrap(),
                hound::SampleFormat::Int => {
                    let full = (1i64 << (format.bits_per_sample - 1)) as f32 - 1.0;
                    writer.write_sample((sample * full) as i32).unwrap();
                }
            }
        }
        writer.finalize().unwrap();
        bytes.into_inner()
    }

    #[test]
    fn every_built_in_sound_can_be_played_at_any_volume() {
        for id in 1..=19 {
            let bytes = catalog::sound(id).unwrap();
            let loud = decode(bytes, 100).unwrap();
            assert_eq!((loud.channels, loud.rate), (1, 44_100), "{id}");
            let peak = |it: &Recording| it.samples.iter().map(|s| i32::from(*s).abs()).max();
            let quiet = decode(bytes, 20).unwrap();
            let (loud, quiet) = (peak(&loud).unwrap(), peak(&quiet).unwrap());
            assert!((quiet * 5 - loud).abs() < 10, "{id}: {loud} {quiet}");
            assert_eq!(peak(&decode(bytes, 0).unwrap()), Some(0));
        }
        assert_eq!(catalog::sound(20), None);
    }

    #[test]
    fn own_files_of_the_usual_kinds_are_read_and_others_are_refused() {
        for (bits_per_sample, sample_format) in [
            (8, hound::SampleFormat::Int),
            (16, hound::SampleFormat::Int),
            (24, hound::SampleFormat::Int),
            (32, hound::SampleFormat::Float),
        ] {
            let format = hound::WavSpec {
                channels: 2,
                sample_rate: 48_000,
                bits_per_sample,
                sample_format,
            };
            let recording = decode(&wave(format, &[0.5, -0.5, 0.0, 1.0]), 100).unwrap();
            assert_eq!(recording.channels, 2);
            for (sample, wanted) in recording.samples.iter().zip([0.5, -0.5, 0.0, 1.0]) {
                let near = f32::from(*sample) / 32_767.0;
                assert!((near - wanted).abs() < 0.02, "{bits_per_sample}: {near}");
            }
        }
        assert_eq!(decode(b"ID3 music", 100), Err(SoundProblem::NotWave));
        assert_eq!(
            check_file(r"C:\there\is\nothing.wav"),
            Some(SoundProblem::Missing)
        );
        assert_eq!(check_file(""), Some(SoundProblem::Missing));
    }
}
