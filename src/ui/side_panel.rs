use iced::widget::{Space, button, column, container, row, rule, scrollable, slider, text};
use iced::{Alignment, Element, Font, Length, font};
use lucide_icons::iced::{icon_list_music, icon_pause, icon_play, icon_volume_2, icon_x};

use crate::app;
use crate::ui;

pub fn render(app: &app::StageEngine) -> Element<app::Message> {
    let header = column![
        row![
            icon_list_music().size(16),
            text(" Playing").size(13).font(Font {
                weight: font::Weight::Bold,
                ..Default::default()
            }),
        ]
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .padding([14, 10]), // Matches the 10 (row) + 4 (button) padding of central panel
        container(rule::horizontal(1)).padding([0, 10]),
    ]
    .spacing(0);

    let active_sounds = app.audio.active_sounds();

    let mut items = column![].spacing(8);

    if active_sounds.is_empty() && app.vanishing_sounds.is_empty() {
        items = items.push(
            container(
                text("Silence")
                    .size(14)
                    .color(iced::Color::from_rgb(0.4, 0.4, 0.4)),
            )
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding(20),
        );
    } else {
        // Build a merged list of (instance_id, entry) sorted by instance_id
        // so vanishing cards stay in their original position
        enum SoundEntry {
            Active {
                idx: usize,
                cue_id: usize,
                inst_id: usize,
                pos: std::time::Duration,
                is_paused: bool,
            },
            Vanishing {
                inst_id: usize,
            },
        }

        let mut entries: Vec<SoundEntry> = Vec::new();

        for (idx, inst_id, cue_id, pos, is_paused) in &active_sounds {
            entries.push(SoundEntry::Active {
                idx: *idx,
                cue_id: *cue_id,
                inst_id: *inst_id,
                pos: *pos,
                is_paused: *is_paused,
            });
        }

        for (inst_id, _data) in &app.vanishing_sounds {
            entries.push(SoundEntry::Vanishing { inst_id: *inst_id });
        }

        entries.sort_by_key(|e| match e {
            SoundEntry::Active { inst_id, .. } => *inst_id,
            SoundEntry::Vanishing { inst_id } => *inst_id,
        });

        for entry in &entries {
            match entry {
                SoundEntry::Active {
                    idx,
                    cue_id,
                    inst_id,
                    pos,
                    is_paused,
                } => {
                    if let Some(cue) = app.find_cue_by_id(*cue_id) {
                        let name = if cue.name.len() > 18 {
                            format!("{}...", &cue.name[..15])
                        } else {
                            cue.name.to_string()
                        };

                        let cache = app.side_waveform_caches.get(inst_id);

                        let item = column![
                            row![
                                icon_volume_2().size(14),
                                text(name).size(13).font(Font {
                                    weight: font::Weight::Bold,
                                    ..Default::default()
                                }),
                                Space::new().width(Length::Fill),
                                button(if *is_paused {
                                    icon_play().size(12)
                                } else {
                                    icon_pause().size(12)
                                })
                                .on_press(app::Message::TogglePause(*idx))
                                .padding(2)
                                .style(button::secondary),
                                button(icon_x().size(12))
                                    .on_press(app::Message::StopIndex(*idx))
                                    .padding(2)
                                    .style(button::secondary),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                            if let Some(cache) = cache {
                                container(ui::Waveform::new_mini(
                                    cue.waveform.as_ref(),
                                    Some(*pos),
                                    cue.duration,
                                    cache,
                                    cue.start,
                                    cue.end,
                                ))
                                .height(30)
                                .width(Length::Fill)
                            } else {
                                container(Space::new()).height(30).width(Length::Fill)
                            },
                            row![
                                text(format!(
                                    "{:02}:{:02}",
                                    (*pos + cue.start).as_secs() / 60,
                                    (*pos + cue.start).as_secs() % 60
                                ))
                                .size(10)
                                .color(iced::Color::from_rgb(0.7, 0.7, 0.7)),
                                Space::new().width(Length::Fill),
                                text(format!(
                                    "{:02}:{:02}",
                                    cue.duration.as_secs() / 60,
                                    cue.duration.as_secs() % 60
                                ))
                                .size(10)
                                .color(iced::Color::from_rgb(0.7, 0.7, 0.7)),
                            ]
                        ]
                        .spacing(2);

                        items = items.push(container(item).padding(8).style(|_theme| {
                            container::Style {
                                background: Some(iced::Background::Color(iced::Color::from_rgb(
                                    0.18, 0.18, 0.18,
                                ))),
                                border: iced::border::rounded(2)
                                    .color(iced::Color::from_rgb(0.3, 0.3, 0.3))
                                    .width(1),
                                ..Default::default()
                            }
                        }));
                    }
                }
                SoundEntry::Vanishing { inst_id } => {
                    if let Some(data) = app.vanishing_sounds.get(inst_id) {
                        let elapsed = data.start_time.elapsed().as_secs_f32();
                        let fade_duration = 0.35;
                        let shrink_duration = 0.25;
                        let total_duration = fade_duration + shrink_duration;

                        let progress = (elapsed / total_duration).min(1.0);

                        let fade_t = (elapsed / fade_duration).min(1.0);
                        let fade_eased = 1.0 - (1.0 - fade_t) * (1.0 - fade_t);
                        let opacity = 1.0 - fade_eased;

                        let shrink_t = if elapsed > fade_duration {
                            ((elapsed - fade_duration) / shrink_duration).min(1.0)
                        } else {
                            0.0
                        };
                        let shrink_eased = 1.0 - (1.0 - shrink_t) * (1.0 - shrink_t);

                        let name = if data.name.len() > 18 {
                            format!("{}...", &data.name[..15])
                        } else {
                            data.name.to_string()
                        };

                        let bg = 0.1;
                        let lerp = |from: f32, to: f32| from + (to - from) * (1.0 - opacity);
                        let text_color = iced::Color::from_rgba(
                            lerp(1.0, bg),
                            lerp(1.0, bg),
                            lerp(1.0, bg),
                            opacity,
                        );
                        let dim_text_color = iced::Color::from_rgba(
                            lerp(0.7, bg),
                            lerp(0.7, bg),
                            lerp(0.7, bg),
                            opacity,
                        );
                        let card_bg = iced::Color::from_rgba(
                            lerp(0.18, bg),
                            lerp(0.18, bg),
                            lerp(0.18, bg),
                            opacity,
                        );
                        let border_color = iced::Color::from_rgba(
                            lerp(0.3, bg),
                            lerp(0.3, bg),
                            lerp(0.3, bg),
                            opacity,
                        );
                        let icon_color = iced::Color::from_rgba(1.0, 1.0, 1.0, opacity);

                        let item = column![
                            row![
                                icon_volume_2().size(14).style(move |_theme| {
                                    iced::widget::text::Style {
                                        color: Some(icon_color),
                                    }
                                }),
                                text(name)
                                    .size(13)
                                    .font(Font {
                                        weight: font::Weight::Bold,
                                        ..Default::default()
                                    })
                                    .color(text_color),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                            {
                                let cache = app.side_waveform_caches.get(inst_id);
                                let waveform = app
                                    .find_cue_by_id(data.cue_id)
                                    .and_then(|c| c.waveform.as_ref());
                                if let (Some(cache), Some(waveform)) = (cache, waveform) {
                                    container(
                                        ui::Waveform::new_mini(
                                            Some(waveform),
                                            None,
                                            data.duration,
                                            cache,
                                            std::time::Duration::ZERO,
                                            None,
                                        )
                                        .opacity(opacity),
                                    )
                                    .height(30)
                                    .width(Length::Fill)
                                } else {
                                    container(Space::new()).height(30).width(Length::Fill)
                                }
                            },
                            row![
                                text("00:00").size(10).color(dim_text_color),
                                Space::new().width(Length::Fill),
                                text(format!(
                                    "{:02}:{:02}",
                                    data.duration.as_secs() / 60,
                                    data.duration.as_secs() % 60
                                ))
                                .size(10)
                                .color(dim_text_color),
                            ]
                        ]
                        .spacing(2);

                        let animated_card =
                            container(item)
                                .padding(8)
                                .width(Length::Fill)
                                .style(move |_theme| container::Style {
                                    background: Some(iced::Background::Color(card_bg)),
                                    border: iced::border::rounded(2).color(border_color).width(1),
                                    ..Default::default()
                                });

                        if progress < 1.0 {
                            if shrink_t <= 0.0 {
                                items = items.push(animated_card);
                            } else {
                                let base_height = 82.0;
                                let current_height = base_height * (1.0 - shrink_eased);
                                items = items.push(
                                    container(Space::new())
                                        .height(Length::Fixed(current_height))
                                        .width(Length::Fill),
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    let volume_controls = container(
        column![
            text("MASTER VOLUME")
                .size(10)
                .font(Font {
                    weight: font::Weight::Bold,
                    ..Default::default()
                })
                .color(iced::Color::from_rgb(0.6, 0.6, 0.6)),
            Space::new().height(6),
            text(format!("{}%", (app.master_volume * 100.0) as i32))
                .size(12)
                .color(iced::Color::from_rgb(0.8, 0.8, 0.8)),
            slider(0.0..=1.0, app.master_volume, |v| {
                app::Message::UpdateCueVolume((0, None), v)
            })
            .step(0.01),
        ]
        .spacing(4)
        .padding(10),
    );

    container(column![
        header,
        container(
            scrollable(items.padding(10))
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(4)
                        .margin(2)
                        .scroller_width(4),
                ))
                .style(|theme, status| {
                    let mut style = scrollable::default(theme, status);
                    style.vertical_rail.background = None;
                    style.vertical_rail.scroller.background =
                        iced::Background::Color(iced::Color::from_rgba(1.0, 1.0, 1.0, 0.1));
                    style.vertical_rail.scroller.border = iced::border::rounded(2);
                    style
                })
                .width(Length::Fill),
        )
        .height(Length::Fill),
        container(rule::horizontal(1)).padding([0, 10]),
        volume_controls,
    ])
    .style(|_theme| container::Style {
        background: Some(iced::Background::Color(iced::Color::from_rgb(
            0.1, 0.1, 0.1,
        ))),
        ..Default::default()
    })
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}
