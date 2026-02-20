use rodio::{Decoder, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use crate::audio;

pub fn generate_waveform(path: PathBuf) -> Option<audio::WaveformData> {
    let file = File::open(&path).ok()?;
    let source = Decoder::new(BufReader::new(file)).ok()?;

    let channel_count = source.channels();
    let sample_rate = source.sample_rate();
    let samples: Vec<f32> = source.collect();
    if samples.is_empty() {
        return None;
    }

    let duration = std::time::Duration::from_secs_f32(
        samples.len() as f32 / channel_count as f32 / sample_rate as f32,
    );

    let mut channel_data =
        vec![Vec::with_capacity(samples.len() / channel_count as usize); channel_count as usize];
    for (i, &sample) in samples.iter().enumerate() {
        channel_data[i % channel_count as usize].push(sample);
    }

    // We keep 1000 points as the "high detail" version
    let target_points = 1000;
    let mut processed_channels = Vec::new();
    let mut global_peak = 0.0f32;

    for samples in channel_data {
        let mut waveform = Vec::with_capacity(target_points * 3);
        let chunk_size = (samples.len() / target_points).max(1);

        for chunk in samples.chunks(chunk_size) {
            let mut min = 0.0f32;
            let mut max = 0.0f32;
            let mut sum_sq = 0.0f32;
            for &s in chunk {
                if s < min {
                    min = s;
                }
                if s > max {
                    max = s;
                }
                sum_sq += s * s;
            }
            let rms = (sum_sq / chunk.len() as f32).sqrt();

            waveform.push(min);
            waveform.push(max);
            waveform.push(rms);

            let abs_peak = min.abs().max(max.abs());
            if abs_peak > global_peak {
                global_peak = abs_peak;
            }
        }
        processed_channels.push(waveform);
    }

    if global_peak > 0.0 {
        for channel in &mut processed_channels {
            for val in channel {
                *val /= global_peak;
            }
        }
    }

    Some(audio::WaveformData {
        channels: channel_count,
        data: processed_channels,
        duration,
    })
}
