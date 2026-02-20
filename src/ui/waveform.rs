use iced::widget::canvas::{self, Cache, Canvas, Frame, Geometry, Path, Program, Text};
use iced::{mouse, Color, Element, Length, Point, Rectangle, Renderer, Theme};
use std::time::Duration;

use crate::app;
use crate::audio;

pub struct Waveform<'a> {
    waveform: Option<&'a audio::WaveformData>,
    playback_pos: Option<Duration>,
    total_duration: Duration,
    is_large: bool,
    cache: &'a Cache,
    start: Duration,
    end: Option<Duration>,
    cue_index: crate::app::EntryIndex,
    opacity: f32,
}

#[derive(Default)]
pub struct State {
    dragging: Option<DraggingMarker>,
    /// Zoom level: 1.0 = full view, 2.0 = 2x zoom, etc.
    zoom: f32,
    /// Start of the visible time window as a ratio of total duration (0.0 to 1.0).
    view_start: f32,
    /// Whether the user is panning with middle mouse button.
    panning: bool,
    /// The cursor X position when panning started.
    pan_anchor_x: f32,
    /// The view_start value when panning started.
    pan_anchor_view: f32,
}

impl State {
    fn view_span(&self) -> f32 {
        (1.0 / self.zoom).min(1.0)
    }

    fn view_end(&self) -> f32 {
        (self.view_start + self.view_span()).min(1.0)
    }

    fn clamp_view(&mut self) {
        let span = self.view_span();
        if self.view_start < 0.0 {
            self.view_start = 0.0;
        }
        if self.view_start + span > 1.0 {
            self.view_start = (1.0 - span).max(0.0);
        }
    }

    fn is_zoomed(&self) -> bool {
        self.zoom > 1.001
    }

    /// Convert a ratio (0..1 of total duration) to pixel X within bounds.
    fn ratio_to_x(&self, ratio: f32, width: f32) -> f32 {
        let span = self.view_span();
        if span <= 0.0 {
            return 0.0;
        }
        ((ratio - self.view_start) / span) * width
    }

    /// Convert a pixel X within bounds to a ratio (0..1 of total duration).
    fn x_to_ratio(&self, x: f32, width: f32) -> f32 {
        let span = self.view_span();
        self.view_start + (x / width) * span
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraggingMarker {
    Start,
    End,
    Playhead,
}

impl<'a> Waveform<'a> {
    pub fn new_large(
        waveform: Option<&'a audio::WaveformData>,
        playback_pos: Option<Duration>,
        total_duration: Duration,
        cache: &'a Cache,
        start: Duration,
        end: Option<Duration>,
        cue_index: crate::app::EntryIndex,
    ) -> Self {
        Self {
            waveform,
            playback_pos,
            total_duration,
            is_large: true,
            cache,
            start,
            end,
            cue_index,
            opacity: 1.0,
        }
    }

    pub fn new_mini(
        waveform: Option<&'a audio::WaveformData>,
        playback_pos: Option<Duration>,
        total_duration: Duration,
        cache: &'a Cache,
        start: Duration,
        end: Option<Duration>,
    ) -> Self {
        Self {
            waveform,
            playback_pos,
            total_duration,
            is_large: false,
            cache,
            start,
            end,
            cue_index: (0, None),
            opacity: 1.0,
        }
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Convert a Duration to a pixel X position, accounting for zoom/pan.
    fn time_to_x(&self, state: &State, time: Duration, width: f32) -> f32 {
        if self.total_duration.as_secs_f32() <= 0.0 {
            return 0.0;
        }
        let ratio = time.as_secs_f32() / self.total_duration.as_secs_f32();
        state.ratio_to_x(ratio, width)
    }

    /// Convert a pixel X position to a Duration, accounting for zoom/pan.
    fn x_to_time(&self, state: &State, x: f32, width: f32) -> Duration {
        let ratio = state.x_to_ratio(x, width).clamp(0.0, 1.0);
        Duration::from_secs_f32(ratio * self.total_duration.as_secs_f32())
    }
}

impl<'a> Program<app::Message> for Waveform<'a> {
    type State = State;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<app::Message>> {
        if !self.is_large {
            return None;
        }

        if state.zoom < 1.0 {
            state.zoom = 1.0;
        }

        let cursor_position = cursor.position_in(bounds)?;

        match event {
            // MARK: Scroll wheel zoom
            iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 50.0,
                };

                if dy.abs() < 0.001 {
                    return None;
                }

                let old_zoom = state.zoom;
                let zoom_factor = 1.15_f32;
                let new_zoom = if dy > 0.0 {
                    (old_zoom * zoom_factor).min(100.0)
                } else {
                    (old_zoom / zoom_factor).max(1.0)
                };

                if (new_zoom - old_zoom).abs() < 0.001 {
                    return None;
                }

                // Anchor zoom to cursor position:
                // The time under the cursor should stay at the same pixel position.
                let cursor_ratio = state.x_to_ratio(cursor_position.x, bounds.width);

                state.zoom = new_zoom;
                let new_span = state.view_span();

                let cursor_frac = cursor_position.x / bounds.width;
                state.view_start = cursor_ratio - cursor_frac * new_span;
                state.clamp_view();

                // If we zoomed back to 1.0, reset exactly
                if new_zoom <= 1.001 {
                    state.zoom = 1.0;
                    state.view_start = 0.0;
                }

                return Some(canvas::Action::capture());
            }

            // MARK: Middle mouse panning
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                if state.is_zoomed() {
                    state.panning = true;
                    state.pan_anchor_x = cursor_position.x;
                    state.pan_anchor_view = state.view_start;
                    return Some(canvas::Action::capture());
                }
            }

            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Middle)) => {
                if state.panning {
                    state.panning = false;
                    return Some(canvas::Action::capture());
                }
            }

            // MARK: Left mouse button
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let x_start = self.time_to_x(state, self.start, bounds.width);
                let x_end =
                    self.time_to_x(state, self.end.unwrap_or(self.total_duration), bounds.width);
                let x_playhead = self
                    .playback_pos
                    .map(|pos| self.time_to_x(state, pos + self.start, bounds.width))
                    .unwrap_or(-100.0);

                let top_grab_height = 10.0;
                let threshold = if cursor_position.y <= top_grab_height {
                    12.0
                } else {
                    6.0
                };

                if (cursor_position.x - x_start).abs() < threshold {
                    state.dragging = Some(DraggingMarker::Start);
                    return Some(canvas::Action::capture());
                } else if (cursor_position.x - x_end).abs() < threshold {
                    state.dragging = Some(DraggingMarker::End);
                    return Some(canvas::Action::capture());
                } else if (cursor_position.x - x_playhead).abs() < threshold {
                    state.dragging = Some(DraggingMarker::Playhead);
                    return Some(canvas::Action::capture());
                }

                let absolute = self.x_to_time(state, cursor_position.x, bounds.width);
                let clamped = absolute
                    .max(self.start)
                    .min(self.end.unwrap_or(self.total_duration));
                let position = clamped.saturating_sub(self.start);
                state.dragging = Some(DraggingMarker::Playhead);
                return Some(canvas::Action::publish(app::Message::SeekCue(
                    self.cue_index,
                    position,
                )));
            }

            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging == Some(DraggingMarker::Playhead) {
                    let absolute = self.x_to_time(state, cursor_position.x, bounds.width);
                    let clamped = absolute
                        .max(self.start)
                        .min(self.end.unwrap_or(self.total_duration));
                    let position = clamped.saturating_sub(self.start);
                    state.dragging = None;
                    return Some(canvas::Action::publish(app::Message::EndSeek(
                        self.cue_index,
                        position,
                    )));
                }
                state.dragging = None;
                return Some(canvas::Action::capture());
            }

            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.panning {
                    let dx = cursor_position.x - state.pan_anchor_x;
                    let span = state.view_span();
                    let delta_ratio = (dx / bounds.width) * span;
                    state.view_start = state.pan_anchor_view - delta_ratio;
                    state.clamp_view();
                    return Some(canvas::Action::capture());
                }

                if let Some(marker) = state.dragging {
                    let new_duration = self.x_to_time(state, cursor_position.x, bounds.width);

                    match marker {
                        DraggingMarker::Start => {
                            let end_val = self.end.unwrap_or(self.total_duration);
                            let new_start = if new_duration < end_val {
                                new_duration
                            } else {
                                end_val.saturating_sub(Duration::from_millis(100))
                            };
                            return Some(canvas::Action::publish(app::Message::UpdateCueStart(
                                self.cue_index,
                                new_start,
                            )));
                        }
                        DraggingMarker::End => {
                            let new_end = if new_duration > self.start {
                                new_duration
                            } else {
                                self.start + Duration::from_millis(100)
                            };
                            return Some(canvas::Action::publish(app::Message::UpdateCueEnd(
                                self.cue_index,
                                new_end.min(self.total_duration),
                            )));
                        }
                        DraggingMarker::Playhead => {
                            let clamped = new_duration
                                .max(self.start)
                                .min(self.end.unwrap_or(self.total_duration));
                            let position = clamped.saturating_sub(self.start);
                            return Some(canvas::Action::publish(app::Message::SeekCueDragging(
                                self.cue_index,
                                position,
                            )));
                        }
                    }
                }
            }
            _ => {}
        }

        None
    }

    fn draw(
        &self,
        state: &Self::State,
        _renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let is_zoomed = state.is_zoomed();

        // When zoomed, we skip the cache and draw fresh each frame since the
        // view window can change via scroll/pan without external cache invalidation.
        // When not zoomed, use the existing cache for performance.
        let waveform_geometry = if is_zoomed {
            let mut frame = Frame::new(_renderer, bounds.size());

            // Background
            frame.fill_rectangle(
                Point::ORIGIN,
                bounds.size(),
                Color::from_rgb(0.02, 0.02, 0.02),
            );

            if let Some(waveform) = self.waveform {
                let height = bounds.height;

                if self.is_large && waveform.channels == 2 && height > 100.0 {
                    let h = height / 2.0;
                    self.draw_channel_zoomed(&mut frame, 0.0, h, &waveform.data[0], state);
                    self.draw_channel_zoomed(&mut frame, h, h, &waveform.data[1], state);
                } else {
                    for channel in &waveform.data {
                        self.draw_channel_zoomed(&mut frame, 0.0, height, channel, state);
                    }
                }
            }

            frame.into_geometry()
        } else {
            self.cache.draw(_renderer, bounds.size(), |frame| {
                // Background
                frame.fill_rectangle(
                    Point::ORIGIN,
                    bounds.size(),
                    Color::from_rgb(0.02, 0.02, 0.02),
                );

                if let Some(waveform) = self.waveform {
                    let height = bounds.height;

                    if self.is_large && waveform.channels == 2 && height > 100.0 {
                        let h = height / 2.0;
                        self.draw_channel_static(frame, 0.0, h, &waveform.data[0]);
                        self.draw_channel_static(frame, h, h, &waveform.data[1]);
                    } else {
                        for channel in &waveform.data {
                            self.draw_channel_static(frame, 0.0, height, channel);
                        }
                    }
                }
            })
        };

        let mut overlay_frame = Frame::new(_renderer, bounds.size());

        // Markers and dimming
        if self.total_duration.as_secs_f32() > 0.0 {
            let x_start = self.time_to_x(state, self.start, bounds.width);
            let x_end =
                self.time_to_x(state, self.end.unwrap_or(self.total_duration), bounds.width);

            if self.is_large {
                // Start dimming - only draw the visible portion
                if x_start > 0.0 {
                    overlay_frame.fill_rectangle(
                        Point::ORIGIN,
                        iced::Size::new(x_start.min(bounds.width), bounds.height),
                        Color::from_rgba(0.0, 0.0, 0.0, 0.4),
                    );
                }

                // End dimming
                if x_end < bounds.width {
                    let left = x_end.max(0.0);
                    overlay_frame.fill_rectangle(
                        Point::new(left, 0.0),
                        iced::Size::new(bounds.width - left, bounds.height),
                        Color::from_rgba(0.0, 0.0, 0.0, 0.4),
                    );
                }
            }

            // Start line - only draw if visible
            if x_start >= -2.0 && x_start <= bounds.width + 2.0 {
                let start_line =
                    Path::line(Point::new(x_start, 0.0), Point::new(x_start, bounds.height));
                overlay_frame.stroke(
                    &start_line,
                    canvas::Stroke::default()
                        .with_color(Color::from_rgb(0.0, 1.0, 0.0))
                        .with_width(if self.is_large { 2.0 } else { 1.0 }),
                );

                if self.is_large {
                    let notch_width = 7.25;
                    let notch_height = 12.0;
                    let notch_slant = 5.0;
                    let edge_threshold = 18.0;

                    let start_inward = x_start < edge_threshold;
                    let start_dir = if start_inward { 1.0 } else { -1.0 };

                    let mut start_notch = canvas::path::Builder::new();
                    start_notch.move_to(Point::new(x_start, 0.0));
                    start_notch.line_to(Point::new(x_start + start_dir * notch_width, 0.0));
                    start_notch.line_to(Point::new(
                        x_start + start_dir * notch_width,
                        notch_height - notch_slant,
                    ));
                    start_notch.line_to(Point::new(x_start, notch_height));
                    start_notch.close();
                    overlay_frame.fill(&start_notch.build(), Color::from_rgb(0.0, 1.0, 0.0));
                }
            }

            // End line - only draw if visible
            if x_end >= -2.0 && x_end <= bounds.width + 2.0 {
                let end_line = Path::line(Point::new(x_end, 0.0), Point::new(x_end, bounds.height));
                overlay_frame.stroke(
                    &end_line,
                    canvas::Stroke::default()
                        .with_color(Color::from_rgb(1.0, 1.0, 0.0))
                        .with_width(if self.is_large { 2.0 } else { 1.0 }),
                );

                if self.is_large {
                    let notch_width = 7.25;
                    let notch_height = 12.0;
                    let notch_slant = 5.0;
                    let edge_threshold = 18.0;

                    let end_inward = bounds.width - x_end < edge_threshold;
                    let end_dir = if end_inward { -1.0 } else { 1.0 };

                    let mut end_notch = canvas::path::Builder::new();
                    end_notch.move_to(Point::new(x_end, 0.0));
                    end_notch.line_to(Point::new(x_end + end_dir * notch_width, 0.0));
                    end_notch.line_to(Point::new(
                        x_end + end_dir * notch_width,
                        notch_height - notch_slant,
                    ));
                    end_notch.line_to(Point::new(x_end, notch_height));
                    end_notch.close();
                    overlay_frame.fill(&end_notch.build(), Color::from_rgb(1.0, 1.0, 0.0));
                }
            }
        }

        // Playhead
        if let Some(pos) = self.playback_pos {
            if self.total_duration.as_secs_f32() > 0.0 {
                let absolute_pos = pos + self.start;
                let x = self.time_to_x(state, absolute_pos, bounds.width);
                let x = x.clamp(0.0, bounds.width);

                if x >= 0.0 && x <= bounds.width {
                    let path = Path::line(Point::new(x, 0.0), Point::new(x, bounds.height));
                    overlay_frame.stroke(
                        &path,
                        canvas::Stroke::default()
                            .with_color(Color::from_rgb(1.0, 0.0, 0.0))
                            .with_width(2.0),
                    );
                }
            }
        }

        // Time labels
        if self.is_large && self.total_duration.as_secs_f32() > 0.0 {
            let view_start_ratio = state.view_start.max(0.0);
            let view_end_ratio = state.view_end().min(1.0);

            let label_count = 6;
            let y = bounds.height - 14.0;
            for i in 0..label_count {
                let frac = i as f32 / (label_count - 1) as f32;
                let ratio = view_start_ratio + frac * (view_end_ratio - view_start_ratio);
                let seconds = ratio * self.total_duration.as_secs_f32();
                let label = format_duration(Duration::from_secs_f32(seconds));
                let x = frac * bounds.width;
                overlay_frame.fill_text(Text {
                    content: label,
                    position: Point::new(x, y),
                    color: Color::from_rgba(0.7, 0.7, 0.7, 0.8),
                    size: iced::Pixels(11.0),
                    align_x: iced::alignment::Horizontal::Center.into(),
                    align_y: iced::alignment::Vertical::Center.into(),
                    ..Text::default()
                });
            }

            // Zoom indicator when zoomed
            if is_zoomed {
                let zoom_text = format!("{:.1}x", state.zoom);
                overlay_frame.fill_text(Text {
                    content: zoom_text,
                    position: Point::new(bounds.width - 4.0, 4.0),
                    color: Color::from_rgba(0.7, 0.7, 0.7, 0.6),
                    size: iced::Pixels(10.0),
                    align_x: iced::alignment::Horizontal::Right.into(),
                    align_y: iced::alignment::Vertical::Top.into(),
                    ..Text::default()
                });
            }
        }

        // Opacity fade overlay (for vanishing cards)
        if self.opacity < 1.0 {
            overlay_frame.fill_rectangle(
                Point::ORIGIN,
                bounds.size(),
                Color::from_rgba(0.1, 0.1, 0.1, 1.0 - self.opacity),
            );
        }

        vec![waveform_geometry, overlay_frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if !self.is_large {
            return mouse::Interaction::default();
        }

        if state.panning {
            return mouse::Interaction::Grabbing;
        }

        if state.dragging.is_some() {
            return mouse::Interaction::ResizingHorizontally;
        }

        if let Some(cursor_position) = cursor.position_in(bounds) {
            let x_start = self.time_to_x(state, self.start, bounds.width);
            let x_end =
                self.time_to_x(state, self.end.unwrap_or(self.total_duration), bounds.width);
            let x_playhead = self
                .playback_pos
                .map(|pos| self.time_to_x(state, pos + self.start, bounds.width))
                .unwrap_or(-100.0);

            let top_grab_height = 10.0;
            let threshold = if cursor_position.y <= top_grab_height {
                12.0
            } else {
                6.0
            };

            if (cursor_position.x - x_start).abs() < threshold
                || (cursor_position.x - x_end).abs() < threshold
                || (cursor_position.x - x_playhead).abs() < threshold
            {
                return mouse::Interaction::ResizingHorizontally;
            }
        }

        mouse::Interaction::default()
    }
}

impl<'a> Waveform<'a> {
    /// Draw a channel without zoom (full view, used for cached layer).
    fn draw_channel_static(&self, frame: &mut Frame, y_offset: f32, height: f32, waveform: &[f32]) {
        let n_buckets = waveform.len() / 3;
        if n_buckets < 2 {
            return;
        }

        let width = frame.width();
        let y_mid = y_offset + height / 2.0;
        let h_max = height * 0.45;

        let peak_color = Color::from_rgb(0.4, 0.6, 1.0);
        let rms_color = Color::from_rgb(0.2, 0.4, 0.8);

        let step = if self.is_large { 1 } else { 4 };
        let bucket_width = if n_buckets > 1 {
            width / (n_buckets - 1) as f32
        } else {
            1.0
        };
        let stroke_width = if self.is_large {
            bucket_width.clamp(1.0, 3.0)
        } else {
            bucket_width.clamp(1.0, 2.0)
        };

        let mut peak_builder = canvas::path::Builder::new();
        let mut rms_builder = canvas::path::Builder::new();

        for i in (0..n_buckets).step_by(step) {
            let x = (i as f32 / (n_buckets - 1) as f32) * width;
            let min = waveform[i * 3];
            let max = waveform[i * 3 + 1];
            let rms = waveform[i * 3 + 2];

            peak_builder.move_to(Point::new(x, y_mid + min * h_max));
            peak_builder.line_to(Point::new(x, y_mid + max * h_max));

            rms_builder.move_to(Point::new(x, y_mid - rms * h_max));
            rms_builder.line_to(Point::new(x, y_mid + rms * h_max));
        }

        frame.stroke(
            &peak_builder.build(),
            canvas::Stroke::default()
                .with_color(peak_color)
                .with_width(stroke_width),
        );
        frame.stroke(
            &rms_builder.build(),
            canvas::Stroke::default()
                .with_color(rms_color)
                .with_width(stroke_width),
        );

        // Mid line
        let mid_path = Path::line(Point::new(0.0, y_mid), Point::new(width, y_mid));
        frame.stroke(
            &mid_path,
            canvas::Stroke::default()
                .with_color(Color::from_rgba(0.3, 0.3, 0.3, 0.5))
                .with_width(1.0),
        );
    }

    /// Draw a channel with zoom/pan applied. Only renders visible buckets.
    fn draw_channel_zoomed(
        &self,
        frame: &mut Frame,
        y_offset: f32,
        height: f32,
        waveform: &[f32],
        state: &State,
    ) {
        let n_buckets = waveform.len() / 3;
        if n_buckets < 2 {
            return;
        }

        let width = frame.width();
        let y_mid = y_offset + height / 2.0;
        let h_max = height * 0.45;

        let peak_color = Color::from_rgb(0.4, 0.6, 1.0);
        let rms_color = Color::from_rgb(0.2, 0.4, 0.8);

        let view_start = state.view_start;
        let view_end = state.view_end();

        // Determine the range of buckets visible
        let first_bucket =
            ((view_start * (n_buckets - 1) as f32).floor() as i32 - 1).max(0) as usize;
        let last_bucket =
            ((view_end * (n_buckets - 1) as f32).ceil() as usize + 1).min(n_buckets - 1);

        // Calculate stroke width based on zoomed bucket spacing
        let bucket_ratio = 1.0 / (n_buckets - 1) as f32;
        let zoomed_bucket_width = (bucket_ratio / (view_end - view_start)) * width;
        let stroke_width = zoomed_bucket_width.clamp(1.0, 3.0);

        let mut peak_builder = canvas::path::Builder::new();
        let mut rms_builder = canvas::path::Builder::new();

        for i in first_bucket..=last_bucket {
            let bucket_ratio = i as f32 / (n_buckets - 1) as f32;
            let x = state.ratio_to_x(bucket_ratio, width);

            let min = waveform[i * 3];
            let max = waveform[i * 3 + 1];
            let rms = waveform[i * 3 + 2];

            peak_builder.move_to(Point::new(x, y_mid + min * h_max));
            peak_builder.line_to(Point::new(x, y_mid + max * h_max));

            rms_builder.move_to(Point::new(x, y_mid - rms * h_max));
            rms_builder.line_to(Point::new(x, y_mid + rms * h_max));
        }

        frame.stroke(
            &peak_builder.build(),
            canvas::Stroke::default()
                .with_color(peak_color)
                .with_width(stroke_width),
        );
        frame.stroke(
            &rms_builder.build(),
            canvas::Stroke::default()
                .with_color(rms_color)
                .with_width(stroke_width),
        );

        // Mid line
        let mid_path = Path::line(Point::new(0.0, y_mid), Point::new(width, y_mid));
        frame.stroke(
            &mid_path,
            canvas::Stroke::default()
                .with_color(Color::from_rgba(0.3, 0.3, 0.3, 0.5))
                .with_width(1.0),
        );
    }

    pub fn view(self) -> Element<'a, app::Message, Theme, Renderer> {
        Canvas::new(self)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn format_duration(d: Duration) -> String {
    let total_secs = d.as_secs_f32();
    let mins = (total_secs / 60.0).floor() as u64;
    let secs = total_secs % 60.0;
    if total_secs < 60.0 {
        // Show fractional seconds when zoomed into short durations
        format!("{:02}:{:04.1}", mins, secs)
    } else {
        format!("{:02}:{:02}", mins, secs as u64)
    }
}

impl<'a> From<Waveform<'a>> for Element<'a, app::Message, Theme, Renderer> {
    fn from(canvas: Waveform<'a>) -> Self {
        canvas.view()
    }
}
