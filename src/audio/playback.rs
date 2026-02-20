use rodio::{Decoder, OutputStream, Sink, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Duration;

struct ActiveSink {
    instance_id: usize,
    cue_id: usize,
    offset: Duration,
    sink: Sink,
    path: PathBuf,
    cue_start: Duration,
    cue_end: Option<Duration>,
    remaining_loops: u32,
    infinite_loop: bool,
}

pub struct PlaybackSystem {
    stream: OutputStream,
    active_sinks: Vec<ActiveSink>,
    next_instance_id: usize,
}

impl PlaybackSystem {
    pub fn new() -> Self {
        let stream = rodio::OutputStreamBuilder::open_default_stream()
            .expect("Failed to open audio output stream");

        Self {
            stream,
            active_sinks: Vec::new(),
            next_instance_id: 0,
        }
    }

    pub fn play(
        &mut self,
        cue_id: usize,
        path: &Path,
        start: Duration,
        end: Option<Duration>,
        volume: f32,
        offset: Duration,
        loop_count: u32,
        infinite_loop: bool,
    ) {
        match File::open(path) {
            Ok(file) => {
                let source = Decoder::new(BufReader::new(file));
                match source {
                    Ok(source) => {
                        let new_sink = Sink::connect_new(self.stream.mixer());
                        new_sink.set_volume(volume);

                        let source = source.skip_duration(start);
                        if let Some(end_time) = end {
                            if end_time > start {
                                new_sink.append(source.take_duration(end_time - start));
                            } else {
                                new_sink.append(source);
                            }
                        } else {
                            new_sink.append(source);
                        }

                        let instance_id = self.next_instance_id;
                        self.next_instance_id += 1;
                        self.active_sinks.push(ActiveSink {
                            instance_id,
                            cue_id,
                            offset,
                            sink: new_sink,
                            path: path.to_path_buf(),
                            cue_start: start,
                            cue_end: end,
                            remaining_loops: if infinite_loop {
                                0
                            } else {
                                loop_count.saturating_sub(1)
                            },
                            infinite_loop,
                        });
                    }
                    Err(e) => eprintln!("Error decoding file: {}", e),
                }
            }
            Err(e) => eprintln!("Error opening file: {}", e),
        }
    }

    pub fn set_volume(&mut self, instance_id: usize, volume: f32) {
        if let Some(active) = self
            .active_sinks
            .iter()
            .find(|active| active.instance_id == instance_id)
        {
            active.sink.set_volume(volume);
        }
    }

    pub fn toggle_pause(&mut self, index: usize) {
        if let Some(active) = self.active_sinks.get(index) {
            if active.sink.is_paused() {
                active.sink.play();
            } else {
                active.sink.pause();
            }
        }
    }

    pub fn set_paused_by_cue(&mut self, cue_id: usize, paused: bool) -> bool {
        let index = self
            .active_sinks
            .iter()
            .rposition(|active| active.cue_id == cue_id);

        let Some(index) = index else {
            return false;
        };

        if paused {
            self.active_sinks[index].sink.pause();
        } else {
            self.active_sinks[index].sink.play();
        }

        true
    }

    pub fn is_paused(&self, index: usize) -> bool {
        self.active_sinks
            .get(index)
            .map(|active| active.sink.is_paused())
            .unwrap_or(false)
    }

    pub fn stop_all(&mut self) -> Vec<(usize, usize)> {
        let mut stopped = Vec::new();
        for active in &self.active_sinks {
            active.sink.stop();
            stopped.push((active.instance_id, active.cue_id));
        }
        self.active_sinks.clear();
        stopped
    }

    pub fn stop_index(&mut self, index: usize) -> Option<(usize, usize)> {
        if index < self.active_sinks.len() {
            let active = self.active_sinks.remove(index);
            active.sink.stop();
            Some((active.instance_id, active.cue_id))
        } else {
            None
        }
    }

    pub fn cleanup(&mut self) -> Vec<(usize, usize)> {
        let mut removed = Vec::new();
        let mut to_requeue: Vec<usize> = Vec::new();

        for (i, active) in self.active_sinks.iter().enumerate() {
            if active.sink.empty() {
                if active.infinite_loop || active.remaining_loops > 0 {
                    to_requeue.push(i);
                } else {
                    removed.push((active.instance_id, active.cue_id));
                }
            }
        }

        // Iterate in reverse to preserve indices while re-queuing
        for &i in to_requeue.iter().rev() {
            let active = &mut self.active_sinks[i];
            let volume = active.sink.volume();

            let file = match File::open(&active.path) {
                Ok(file) => file,
                Err(e) => {
                    eprintln!("Error opening file for loop: {}", e);
                    removed.push((active.instance_id, active.cue_id));
                    continue;
                }
            };

            let source = match Decoder::new(BufReader::new(file)) {
                Ok(source) => source,
                Err(e) => {
                    eprintln!("Error decoding file for loop: {}", e);
                    removed.push((active.instance_id, active.cue_id));
                    continue;
                }
            };

            let new_sink = Sink::connect_new(self.stream.mixer());
            new_sink.set_volume(volume);

            let start = active.cue_start;
            let end = active.cue_end;
            let source = source.skip_duration(start);
            if let Some(end_time) = end {
                if end_time > start {
                    new_sink.append(source.take_duration(end_time - start));
                } else {
                    new_sink.append(source);
                }
            } else {
                new_sink.append(source);
            }

            active.sink.stop();
            active.sink = new_sink;
            active.offset = Duration::ZERO;
            if !active.infinite_loop {
                active.remaining_loops -= 1;
            }
        }

        self.active_sinks.retain(|active| {
            !active.sink.empty() || active.infinite_loop || active.remaining_loops > 0
        });

        removed
    }

    pub fn get_pos(&self, cue_id: usize) -> Option<std::time::Duration> {
        self.active_sinks
            .iter()
            .rev()
            .find(|active| active.cue_id == cue_id)
            .map(|active| active.sink.get_pos() + active.offset)
    }

    pub fn active_sounds(&self) -> Vec<(usize, usize, usize, std::time::Duration, bool)> {
        self.active_sinks
            .iter()
            .enumerate()
            .map(|(idx, active)| {
                (
                    idx,
                    active.instance_id,
                    active.cue_id,
                    active.sink.get_pos() + active.offset,
                    active.sink.is_paused(),
                )
            })
            .collect()
    }

    pub fn next_instance_id(&self) -> usize {
        self.next_instance_id
    }

    pub fn set_master_volume(&mut self, volume: f32) {
        for active in &self.active_sinks {
            active.sink.set_volume(volume);
        }
    }

    /// Returns the playback state for a given cue_id:
    /// None = not playing, Some(true) = paused, Some(false) = playing
    pub fn cue_state(&self, cue_id: usize) -> Option<bool> {
        self.active_sinks
            .iter()
            .rev()
            .find(|active| active.cue_id == cue_id)
            .map(|active| active.sink.is_paused())
    }

    pub fn seek(
        &mut self,
        cue_id: usize,
        path: &Path,
        cue_start: Duration,
        cue_end: Option<Duration>,
        volume: f32,
        position: Duration,
    ) -> bool {
        let index = self
            .active_sinks
            .iter()
            .rposition(|active| active.cue_id == cue_id);

        let Some(index) = index else {
            return false;
        };

        let was_paused = self.active_sinks[index].sink.is_paused();
        let instance_id = self.active_sinks[index].instance_id;
        let remaining_loops = self.active_sinks[index].remaining_loops;
        let infinite_loop = self.active_sinks[index].infinite_loop;

        let file = match File::open(path) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("Error opening file: {}", e);
                return false;
            }
        };

        let source = match Decoder::new(BufReader::new(file)) {
            Ok(source) => source,
            Err(e) => {
                eprintln!("Error decoding file: {}", e);
                return false;
            }
        };

        let seek_start = cue_start + position;
        let new_sink = Sink::connect_new(self.stream.mixer());
        new_sink.set_volume(volume);

        let source = source.skip_duration(seek_start);
        if let Some(end_time) = cue_end {
            if end_time > seek_start {
                new_sink.append(source.take_duration(end_time - seek_start));
            } else {
                return false;
            }
        } else {
            new_sink.append(source);
        }

        if was_paused {
            new_sink.pause();
        }

        self.active_sinks[index].sink.stop();
        self.active_sinks[index] = ActiveSink {
            instance_id,
            cue_id,
            offset: position,
            sink: new_sink,
            path: path.to_path_buf(),
            cue_start,
            cue_end,
            remaining_loops,
            infinite_loop,
        };

        true
    }
}
