use iced::widget::{
    button, column, container, row, rule, scrollable, slider, text, toggler, Space,
};
use iced::{font, Alignment, Element, Font, Length};
use std::time::Duration;

use crate::app;
use crate::audio;
use crate::ui;

pub fn render(app: &app::StageEngine) -> Element<app::Message> {
    let content: Element<app::Message> = if let Some(index) = app.selected_entry {
        let (entry_idx, inner) = index;
        match (app.entries.get(entry_idx), inner) {
            // Group header selected
            (Some(audio::CueEntry::Group(group)), None) => group_detail_panel(group, index),
            // A cue is selected (top-level or within group)
            _ => {
                if let Some(cue) = app.get_cue(index) {
                    let playback_pos = if cue.playhead_active {
                        app.audio.get_pos(cue.id).or(Some(cue.playhead_pos))
                    } else {
                        app.audio.get_pos(cue.id)
                    };
                    let total = cue.duration;
                    let trimmed_total = cue.end.unwrap_or(total).saturating_sub(cue.start);
                    let trimmed_current = playback_pos.unwrap_or(Duration::ZERO);

                    let cue_numbers = app.cue_numbers();
                    let cue_num = cue_numbers.get(&index).copied().unwrap_or(0);

                    let tabs = row![
                        tab_button(
                            "Info",
                            app.selected_bottom_tab == app::BottomTab::Info,
                            || { app::Message::SelectBottomTab(app::BottomTab::Info) }
                        ),
                        tab_button(
                            "Time & Loops",
                            app.selected_bottom_tab == app::BottomTab::TimeLoops,
                            || app::Message::SelectBottomTab(app::BottomTab::TimeLoops),
                        ),
                    ]
                    .align_y(Alignment::Center);

                    let top_bar = row![
                        tabs,
                        Space::new().width(Length::Fill),
                        text(&cue.name)
                            .font(Font {
                                weight: font::Weight::Bold,
                                ..Default::default()
                            })
                            .size(16),
                    ]
                    .align_y(Alignment::Center);

                    let waveform_view: Element<app::Message> = if let Some(waveform) = &cue.waveform
                    {
                        let cache = app.waveform_caches.get(&cue.id);
                        if let Some(cache) = cache {
                            container(ui::Waveform::new_large(
                                Some(waveform),
                                playback_pos,
                                total,
                                cache,
                                cue.start,
                                cue.end,
                                index,
                            ))
                            .height(Length::Fill)
                            .width(Length::Fill)
                            .into()
                        } else {
                            empty_state("Initializing cache...")
                        }
                    } else if cue.loading_waveform {
                        empty_state("Loading waveform...")
                    } else {
                        empty_state("No waveform data.")
                    };

                    let tab_body: Element<app::Message> = match app.selected_bottom_tab {
                        app::BottomTab::Info => info_panel(cue, index, total, cue_num),
                        app::BottomTab::TimeLoops => time_loops_panel(
                            cue,
                            index,
                            total,
                            trimmed_current,
                            trimmed_total,
                            waveform_view,
                        ),
                    };

                    column![top_bar, container(rule::horizontal(1)), tab_body]
                        .width(Length::Fill)
                        .into()
                } else {
                    empty_state("No cue selected.")
                }
            }
        }
    } else {
        empty_state("No cue selected.")
    };

    container(content)
        .padding(12)
        .style(|_theme| container::Style {
            background: Some(iced::Background::Color(iced::Color::from_rgb(
                0.08, 0.08, 0.08,
            ))),
            ..Default::default()
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn group_detail_panel<'a>(
    group: &'a audio::CueGroup,
    _index: app::EntryIndex,
) -> Element<'a, app::Message> {
    let info_items = vec![
        key_value("Name", group.name.clone()),
        key_value("Type", "Group".to_string()),
        key_value("Cues", format!("{}", group.cues.len())),
        if group.note.trim().is_empty() {
            key_value("Note", "\u{2014}".to_string())
        } else {
            key_value("Note", group.note.clone())
        },
    ];

    let mut left_column = column![].spacing(4).width(Length::Fill);
    let mut right_column = column![].spacing(4).width(Length::Fill);

    for (idx, item) in info_items.into_iter().enumerate() {
        if idx % 2 == 0 {
            left_column = left_column.push(item);
        } else {
            right_column = right_column.push(item);
        }
    }

    let info_stack = column![
        text("GROUP INFO")
            .size(11)
            .font(Font {
                weight: font::Weight::Bold,
                ..Default::default()
            })
            .color(iced::Color::from_rgb(0.5, 0.5, 0.5)),
        Space::new().height(8),
        row![left_column, right_column].spacing(16),
    ]
    .spacing(4)
    .width(Length::Fill);

    container(info_stack)
        .padding(12)
        .style(|_theme| container::Style {
            background: Some(iced::Background::Color(iced::Color::from_rgb(
                0.11, 0.11, 0.11,
            ))),
            ..Default::default()
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn tab_button<'a>(
    label: &'a str,
    is_active: bool,
    message: impl Fn() -> app::Message + 'a,
) -> Element<'a, app::Message> {
    let text_color = if is_active {
        iced::Color::from_rgb(0.9, 0.9, 0.9)
    } else {
        iced::Color::from_rgb(0.6, 0.6, 0.6)
    };

    button(text(label).size(11).color(text_color))
        .padding([6, 10])
        .style(move |_theme, status| {
            let background = if is_active {
                Some(iced::Background::Color(iced::Color::from_rgb(
                    0.24, 0.24, 0.24,
                )))
            } else if status == button::Status::Hovered {
                Some(iced::Background::Color(iced::Color::from_rgb(
                    0.18, 0.18, 0.18,
                )))
            } else {
                Some(iced::Background::Color(iced::Color::from_rgb(
                    0.12, 0.12, 0.12,
                )))
            };

            button::Style {
                background,
                border: iced::Border {
                    radius: 0.0.into(),
                    width: 1.0,
                    color: if is_active {
                        iced::Color::from_rgb(0.3, 0.3, 0.3)
                    } else {
                        iced::Color::from_rgb(0.2, 0.2, 0.2)
                    },
                },
                text_color,
                ..Default::default()
            }
        })
        .on_press(message())
        .into()
}

fn info_panel(
    cue: &audio::Cue,
    _index: app::EntryIndex,
    total: Duration,
    cue_num: usize,
) -> Element<app::Message> {
    let file_name = cue
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Unknown");
    let file_extension = cue
        .path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("-")
        .to_uppercase();

    let info_items = vec![
        key_value("Name", cue.name.clone()),
        key_value("Number", format!("{:02}", cue_num)),
        key_value("Length", format_duration(total)),
        key_value("Format", file_extension),
        key_value("File", file_name.to_string()),
        key_value("Path", cue.path.to_string_lossy().trim().to_string()),
        if cue.note.trim().is_empty() {
            key_value("Note", "\u{2014}".to_string())
        } else {
            key_value("Note", cue.note.clone())
        },
    ];

    let mut left_column = column![].spacing(4).width(Length::Fill);
    let mut right_column = column![].spacing(4).width(Length::Fill);

    for (idx, item) in info_items.into_iter().enumerate() {
        if idx % 2 == 0 {
            left_column = left_column.push(item);
        } else {
            right_column = right_column.push(item);
        }
    }

    let info_stack = column![
        text("CUE INFO")
            .size(11)
            .font(Font {
                weight: font::Weight::Bold,
                ..Default::default()
            })
            .color(iced::Color::from_rgb(0.5, 0.5, 0.5)),
        Space::new().height(8),
        row![left_column, right_column].spacing(16),
    ]
    .spacing(4)
    .width(Length::Fill);

    container(info_stack)
        .padding(12)
        .style(|_theme| container::Style {
            background: Some(iced::Background::Color(iced::Color::from_rgb(
                0.11, 0.11, 0.11,
            ))),
            ..Default::default()
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn time_loops_panel<'a>(
    cue: &'a audio::Cue,
    index: app::EntryIndex,
    total: Duration,
    trimmed_current: Duration,
    trimmed_total: Duration,
    waveform_view: Element<'a, app::Message>,
) -> Element<'a, app::Message> {
    let loops_panel = column![
        text("LOOP SETTINGS")
            .size(11)
            .font(Font {
                weight: font::Weight::Bold,
                ..Default::default()
            })
            .color(iced::Color::from_rgb(0.5, 0.5, 0.5)),
        Space::new().height(8),
        row![
            text("Infinite")
                .size(10)
                .color(iced::Color::from_rgb(0.6, 0.6, 0.6))
                .width(Length::Fixed(70.0)),
            toggler(cue.infinite_loop)
                .on_toggle(move |enabled| app::Message::SetInfiniteLoop(index, enabled))
                .size(16.0)
                .style(|_theme, status| {
                    let (background, foreground) = match status {
                        toggler::Status::Active { is_toggled }
                        | toggler::Status::Hovered { is_toggled } => {
                            if is_toggled {
                                (
                                    iced::Color::from_rgb(0.25, 0.5, 0.25),
                                    iced::Color::from_rgb(0.85, 0.85, 0.85),
                                )
                            } else {
                                (
                                    iced::Color::from_rgb(0.25, 0.25, 0.25),
                                    iced::Color::from_rgb(0.6, 0.6, 0.6),
                                )
                            }
                        }
                        toggler::Status::Disabled { is_toggled: _ } => (
                            iced::Color::from_rgb(0.15, 0.15, 0.15),
                            iced::Color::from_rgb(0.4, 0.4, 0.4),
                        ),
                    };
                    toggler::Style {
                        background: iced::Background::Color(background),
                        background_border_width: 1.0,
                        background_border_color: iced::Color::from_rgb(0.35, 0.35, 0.35),
                        foreground: iced::Background::Color(foreground),
                        foreground_border_width: 0.0,
                        foreground_border_color: iced::Color::TRANSPARENT,
                        border_radius: Some(8.0.into()),
                        padding_ratio: 0.1,
                        text_color: Some(iced::Color::from_rgb(0.85, 0.85, 0.85)),
                    }
                }),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
        Space::new().height(8),
        row![
            text("Count")
                .size(10)
                .color(iced::Color::from_rgb(0.6, 0.6, 0.6))
                .width(Length::Fixed(70.0)),
            button(
                text("\u{2212}") // minus sign
                    .size(13)
                    .color(iced::Color::from_rgb(0.85, 0.85, 0.85)),
            )
            .padding([2, 8])
            .style(|_theme, status| {
                let background = if status == button::Status::Hovered {
                    Some(iced::Background::Color(iced::Color::from_rgb(
                        0.28, 0.28, 0.28,
                    )))
                } else {
                    Some(iced::Background::Color(iced::Color::from_rgb(
                        0.2, 0.2, 0.2,
                    )))
                };
                button::Style {
                    background,
                    border: iced::Border {
                        radius: 4.0.into(),
                        width: 1.0,
                        color: iced::Color::from_rgb(0.3, 0.3, 0.3),
                    },
                    text_color: iced::Color::from_rgb(0.85, 0.85, 0.85),
                    ..Default::default()
                }
            })
            .on_press(app::Message::DecrementLoopCount(index)),
            container(
                text(cue.loop_count.to_string())
                    .size(12)
                    .color(iced::Color::from_rgb(0.85, 0.85, 0.85)),
            )
            .width(Length::Fixed(30.0))
            .center_x(Length::Fill),
            button(
                text("+")
                    .size(13)
                    .color(iced::Color::from_rgb(0.85, 0.85, 0.85)),
            )
            .padding([2, 8])
            .style(|_theme, status| {
                let background = if status == button::Status::Hovered {
                    Some(iced::Background::Color(iced::Color::from_rgb(
                        0.28, 0.28, 0.28,
                    )))
                } else {
                    Some(iced::Background::Color(iced::Color::from_rgb(
                        0.2, 0.2, 0.2,
                    )))
                };
                button::Style {
                    background,
                    border: iced::Border {
                        radius: 4.0.into(),
                        width: 1.0,
                        color: iced::Color::from_rgb(0.3, 0.3, 0.3),
                    },
                    text_color: iced::Color::from_rgb(0.85, 0.85, 0.85),
                    ..Default::default()
                }
            })
            .on_press(app::Message::IncrementLoopCount(index)),
        ]
        .align_y(Alignment::Center)
        .spacing(4),
    ]
    .spacing(4);

    let gain_panel = column![
        text("GAIN")
            .size(11)
            .font(Font {
                weight: font::Weight::Bold,
                ..Default::default()
            })
            .color(iced::Color::from_rgb(0.5, 0.5, 0.5)),
        Space::new().height(8),
        row![
            text(format!("{:+.1} dB", cue.gain_db))
                .size(10)
                .color(iced::Color::from_rgb(0.7, 0.7, 0.7))
                .width(Length::Fixed(60.0)),
            slider(-40.0..=40.0, cue.gain_db, move |v| {
                app::Message::UpdateCueGain(index, v)
            })
            .step(0.1)
            .width(Length::Fill)
            .height(12.0),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
    ]
    .spacing(4);

    let right_controls = column![loops_panel, gain_panel]
        .width(Length::Fill)
        .padding(12)
        .spacing(4);

    let trim_controls = row![
        text("Start")
            .size(9)
            .color(iced::Color::from_rgb(0.6, 0.6, 0.6)),
        text(format_duration(cue.start))
            .size(9)
            .color(iced::Color::from_rgb(0.7, 0.7, 0.7)),
        slider(
            0.0..=total.as_secs_f32(),
            cue.start.as_secs_f32(),
            move |v| app::Message::UpdateCueStart(index, Duration::from_secs_f32(v)),
        )
        .step(0.01)
        .width(Length::Fixed(110.0))
        .height(12.0),
        container(container(Space::new()).width(1).height(10.0))
            .width(1.0)
            .style(|_theme| container::Style {
                background: Some(iced::Background::Color(iced::Color::from_rgb(
                    0.22, 0.22, 0.22,
                ))),
                ..Default::default()
            })
            .center_y(Length::Shrink),
        text("End")
            .size(9)
            .color(iced::Color::from_rgb(0.6, 0.6, 0.6)),
        text(format_duration(cue.end.unwrap_or(total)))
            .size(9)
            .color(iced::Color::from_rgb(0.7, 0.7, 0.7)),
        slider(
            0.0..=total.as_secs_f32(),
            cue.end.unwrap_or(total).as_secs_f32(),
            move |v| app::Message::UpdateCueEnd(index, Duration::from_secs_f32(v)),
        )
        .step(0.01)
        .width(Length::Fixed(110.0))
        .height(12.0),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let trim_header = container(
        row![
            trim_controls,
            Space::new().width(Length::Fill),
            text(format!(
                "{:02}:{:02}.{:03} / {:02}:{:02}.{:03}",
                trimmed_current.as_secs() / 60,
                trimmed_current.as_secs() % 60,
                trimmed_current.as_millis() % 1000,
                trimmed_total.as_secs() / 60,
                trimmed_total.as_secs() % 60,
                trimmed_total.as_millis() % 1000
            ))
            .size(12)
            .font(Font {
                weight: font::Weight::Medium,
                ..Default::default()
            }),
        ]
        .align_y(Alignment::Center),
    )
    .align_y(Alignment::Center)
    .height(Length::Fixed(28.0));

    container(
        row![
            column![trim_header, waveform_view]
                .width(Length::Fill)
                .spacing(0)
                .padding(iced::Padding {
                    left: 8.0,
                    bottom: 8.0,
                    ..Default::default()
                }),
            container(rule::vertical(1)).padding(iced::Padding {
                left: 12.0,
                right: 12.0,
                ..Default::default()
            }),
            scrollable(right_controls)
                .width(Length::Fixed(220.0))
                .height(Length::Fill)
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
                }),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .style(|_theme| container::Style {
        background: Some(iced::Background::Color(iced::Color::from_rgb(
            0.11, 0.11, 0.11,
        ))),
        ..Default::default()
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn empty_state(message: &str) -> Element<app::Message> {
    container(
        text(message)
            .size(14)
            .color(iced::Color::from_rgb(0.5, 0.5, 0.5)),
    )
    .height(Length::Fill)
    .width(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

fn key_value(label: &str, value: String) -> Element<app::Message> {
    row![
        text(label)
            .size(10)
            .color(iced::Color::from_rgb(0.6, 0.6, 0.6))
            .width(Length::Fixed(80.0)),
        text(value).size(12).width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn format_duration(d: Duration) -> String {
    format!(
        "{:02}:{:02}.{:03}",
        d.as_secs() / 60,
        d.as_secs() % 60,
        d.as_millis() % 1000
    )
}
