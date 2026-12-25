use anyhow::{Context, Result, bail};
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::mpsc::{self, Receiver, SyncSender};

pub const FRAME: usize = 640; // 40 ms at 16 kHz
type Audio = Result<[f32; FRAME], cpal::StreamError>;

pub fn devices() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .into_iter()
        .flatten()
        .filter_map(|d| d.name().ok())
        .collect()
}

pub fn open(name: &str) -> Result<(Stream, Receiver<Audio>)> {
    let host = cpal::default_host();
    let mic = if name.is_empty() {
        host.default_input_device()
    } else {
        host.input_devices()?
            .find(|d| d.name().ok().as_deref() == Some(name))
    }
    .context("Microphone unavailable. Refresh the list and select an input.")?;
    let config = mic.default_input_config()?;
    let (tx, rx) = mpsc::sync_channel(50);
    let stream = match config.sample_format() {
        SampleFormat::F32 => capture::<f32>(&mic, config.into(), tx),
        SampleFormat::I16 => capture::<i16>(&mic, config.into(), tx),
        SampleFormat::I32 => capture::<i32>(&mic, config.into(), tx),
        SampleFormat::U16 => capture::<u16>(&mic, config.into(), tx),
        other => bail!("Unsupported input format {other}"),
    }?;
    stream.play()?;
    Ok((stream, rx))
}

fn capture<T: SizedSample>(
    mic: &Device,
    config: StreamConfig,
    tx: SyncSender<Audio>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let rate = config.sample_rate.0;
    let err = tx.clone();
    let mut frame = [0.; FRAME];
    let mut index = 0;
    let mut sum = 0.;
    let mut left = rate;

    Ok(mic.build_input_stream(
        &config,
        move |data: &[T], _| {
            for samples in data.chunks_exact(channels) {
                let mono =
                    samples.iter().map(|&s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
                // Average each output interval, splitting fractional input samples
                // across intervals so even 44.1 kHz stays in sync across callbacks.
                let mut width = tinyasr::SAMPLE_RATE;
                while width > 0 {
                    let n = width.min(left);
                    sum += mono * n as f32;
                    width -= n;
                    left -= n;
                    if left == 0 {
                        frame[index] = sum / rate as f32;
                        sum = 0.;
                        left = rate;
                        index += 1;
                        if index == FRAME {
                            let _ = tx.try_send(Ok(frame));
                            index = 0;
                        }
                    }
                }
            }
        },
        move |error| {
            let _ = err.try_send(Err(error));
        },
        None,
    )?)
}

#[derive(Default)]
pub struct Gate {
    hold: usize,
}

impl Gate {
    pub fn process(&mut self, frame: &mut [f32], threshold: Option<f32>) -> f32 {
        let power = frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32;
        let db = 10. * power.max(1e-9).log10();
        if threshold.is_none_or(|min| db >= min) {
            self.hold = 10;
        } else if self.hold > 0 {
            self.hold -= 1;
        } else {
            // Preserve silence so tinyasr still sees pauses and finalizes sentences.
            frame.fill(0.);
        }
        db
    }
}

pub fn cue(enabled: bool) {
    std::thread::spawn(move || {
        let Some(speaker) = cpal::default_host().default_output_device() else {
            return;
        };
        let Ok(config) = speaker.default_output_config() else {
            return;
        };
        let stream = match config.sample_format() {
            SampleFormat::F32 => tones::<f32>(&speaker, config.into(), enabled),
            SampleFormat::I16 => tones::<i16>(&speaker, config.into(), enabled),
            SampleFormat::I32 => tones::<i32>(&speaker, config.into(), enabled),
            SampleFormat::U16 => tones::<u16>(&speaker, config.into(), enabled),
            _ => return,
        };
        if let Ok(stream) = stream
            && stream.play().is_ok()
        {
            std::thread::sleep(std::time::Duration::from_millis(320));
        }
    });
}

fn tones<T: SizedSample + FromSample<f32>>(
    speaker: &Device,
    config: StreamConfig,
    enabled: bool,
) -> Result<Stream> {
    let rate = config.sample_rate.0 as f32;
    let channels = config.channels as usize;
    let mut i = 0;
    Ok(speaker.build_output_stream(
        &config,
        move |out: &mut [T], _| {
            for frame in out.chunks_exact_mut(channels) {
                let t = i as f32 / rate;
                let hz = if (t < 0.08) == enabled { 590. } else { 880. };
                let fade = (std::f32::consts::PI * (t % 0.08) / 0.08).sin();
                let level = if t < 0.16 {
                    0.10 * fade * (std::f32::consts::TAU * t * hz).sin()
                } else {
                    0.
                };
                frame.fill(T::from_sample(level));
                i += 1;
            }
        },
        |_| {},
        None,
    )?)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_holds_then_supplies_silence() {
        let mut gate = Gate::default();
        let mut quiet = [0.001; FRAME];
        gate.process(&mut [0.5; FRAME], Some(-40.));
        gate.process(&mut quiet, Some(-40.));
        assert_eq!(quiet[0], 0.001);
        for _ in 0..10 {
            gate.process(&mut quiet, Some(-40.));
        }
        assert_eq!(quiet[0], 0.);
    }
}
