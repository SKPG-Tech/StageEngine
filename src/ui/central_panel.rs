use iced::widget::{
    button, column, container, mouse_area, row, rule, scrollable, text, text_input, Space,
};
use iced::{Alignment, Element, Length};
use lucide_icons::iced::{
    icon_chevron_down, icon_chevron_right, icon_folder, icon_grip_vertical, icon_pause, icon_play,
    icon_plus, icon_square, icon_trash_2,
};

use crate::app;
use crate::audio;

pub fn render(app: &app::StageEngine) -> Element<app::Message> {
    let controls = row![
        button(row![icon_plus().size(16), text(" Import Cue").size(13)].spacing(5))
            .on_press(app::Message::OpenFilePicker)
            .padding([4, 10])
            .style(button::text),
        button(row![icon_folder().size(16), text(" New Group").size(13)].spacing(5))
            .on_press(app::Message::CreateGroup)
            .padding([4, 10])
            .style(button::text),
        button(row![icon_square().size(16), text(" Stop All (Esc)").size(13)].spacing(5))
            .on_press(app::Message::StopAll)
            .padding([4, 10])
            .style(button::text),
        Space::new().width(Length::Fill),
        button(row![icon_trash_2().size(16), text(" Clear All").size(13)].spacing(5))
            .on_press(app::Message::ClearAll)
            .padding([4, 10])
            .style(button::text),
    ]
    .spacing(10)
    .padding(10)
    .align_y(Alignment::Center);

    let content: Element<app::Message> = if app.is_empty() {
        container(
            text("Cue list is empty.\n\nUse 'Import Cue' to add sounds or 'New Group' to create a group.")
                .align_x(iced::alignment::Horizontal::Center)
                .size(16)
                .color(iced::Color::from_rgb(0.4, 0.4, 0.4)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        let handle_column_width = 29.0;
        let mut cue_list = column![
            row![
                Space::new().width(Length::Fixed(handle_column_width)),
                text("#")
                    .size(11)
                    .width(Length::Fixed(30.0))
                    .color(iced::Color::from_rgb(0.55, 0.55, 0.55)),
                text("Name")
                    .size(11)
                    .width(Length::Fill)
                    .color(iced::Color::from_rgb(0.55, 0.55, 0.55)),
                text("Note")
                    .size(11)
                    .width(Length::Fill)
                    .color(iced::Color::from_rgb(0.55, 0.55, 0.55)),
                text("").size(11).width(Length::Fixed(28.0)),
            ]
            .padding([2, 8])
            .spacing(4)
            .align_y(Alignment::Center),
            container(rule::horizontal(1)).padding([0, 10]),
        ]
        .spacing(1);

        let display_list = app.flat_display_list();
        let cue_numbers = app.cue_numbers();

        for (flat_idx, (entry_idx, is_group_header)) in display_list.iter().enumerate() {
            let entry_idx = *entry_idx;
            let is_group_header = *is_group_header;
            let is_selected = app.selected_entry == Some(entry_idx);
            let is_editing = app.editing_entry == Some(entry_idx);
            let is_editing_note = app.editing_note_entry == Some(entry_idx);

            let entry_id = match &app.entries[entry_idx.0] {
                audio::CueEntry::Single(cue) => cue.id,
                audio::CueEntry::Group(group) => {
                    if entry_idx.1.is_some() {
                        group.cues[entry_idx.1.unwrap()].id
                    } else {
                        group.id
                    }
                }
            };
            let progress = *app.hover_progress.get(&entry_id).unwrap_or(&0.0);

            if is_group_header {
                let group = match &app.entries[entry_idx.0] {
                    audio::CueEntry::Group(g) => g,
                    _ => continue,
                };

                let collapse_icon: Element<app::Message> = if group.collapsed {
                    icon_chevron_right().size(14).into()
                } else {
                    icon_chevron_down().size(14).into()
                };

                let group_entry_idx = entry_idx.0;

                let max_handle_width = 25.0;
                let current_handle_width = progress * max_handle_width;
                let slide_offset = (1.0 - progress) * max_handle_width;

                let handle: Element<app::Message> =
                    container(icon_grip_vertical().size(14).style(|_theme| {
                        iced::widget::text::Style {
                            color: Some(iced::Color::from_rgba(1.0, 1.0, 1.0, 0.75)),
                        }
                    }))
                    .width(Length::Fixed(current_handle_width))
                    .center_x(Length::Fixed(max_handle_width))
                    .clip(true)
                    .into();

                let handle_spacing = iced::Padding {
                    left: slide_offset,
                    ..Default::default()
                };

                let handle_area = mouse_area(
                    container(handle)
                        .width(Length::Fixed(handle_column_width))
                        .padding(handle_spacing),
                )
                .on_enter(app::Message::CueHovered(Some(flat_idx)))
                .on_exit(app::Message::CueHovered(None))
                .on_press(app::Message::StartDraggingCue(flat_idx))
                .interaction(if cfg!(target_os = "windows") {
                    iced::mouse::Interaction::default()
                } else {
                    iced::mouse::Interaction::Grab
                });

                let group_name = &group.name;
                let group_note = &group.note;

                let name_field: Element<app::Message> = if is_editing {
                    text_input("Group name...", &app.editing_name)
                        .on_input(app::Message::RenameInput)
                        .on_submit(app::Message::FinishRename)
                        .size(12)
                        .width(Length::Fill)
                        .into()
                } else {
                    button(
                        row![
                            icon_folder().size(13).style(|_theme| {
                                iced::widget::text::Style {
                                    color: Some(iced::Color::from_rgb(0.7, 0.6, 0.3)),
                                }
                            }),
                            text(group_name.clone()).size(13),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([4, 0])
                    .style(button::text)
                    .on_press(app::Message::SelectCue(entry_idx))
                    .into()
                };

                let note_field: Element<app::Message> = if is_editing_note {
                    text_input("Note...", group_note)
                        .on_input(move |note| app::Message::CueNoteChanged(entry_idx, note))
                        .on_submit(app::Message::FinishNoteEdit)
                        .size(12)
                        .width(Length::Fill)
                        .into()
                } else {
                    let note_label: Element<app::Message> = if group_note.trim().is_empty() {
                        Space::new().into()
                    } else {
                        text(group_note.clone()).size(12).into()
                    };

                    button(note_label)
                        .padding([4, 0])
                        .width(Length::Fill)
                        .style(button::text)
                        .on_press(app::Message::NoteClicked(entry_idx))
                        .into()
                };

                // Collapse toggle button (in the # column)
                let collapse_btn: Element<app::Message> = button(
                    container(collapse_icon)
                        .width(Length::Fixed(30.0))
                        .center_x(Length::Fixed(30.0))
                        .center_y(Length::Shrink),
                )
                .padding(0)
                .width(Length::Fixed(30.0))
                .style(button::text)
                .on_press(app::Message::ToggleGroupCollapse(group_entry_idx))
                .into();

                let row_content = row![
                    handle_area,
                    collapse_btn,
                    name_field,
                    note_field,
                    Space::new().width(Length::Fixed(28.0)),
                ]
                .spacing(4)
                .align_y(Alignment::Center);

                let entry =
                    container(row_content)
                        .padding([1, 8])
                        .style(move |_theme| container::Style {
                            background: if is_selected {
                                Some(iced::Background::Color(iced::Color::from_rgba(
                                    0.7, 0.6, 0.3, 0.1,
                                )))
                            } else {
                                Some(iced::Background::Color(iced::Color::from_rgba(
                                    1.0, 1.0, 1.0, 0.02,
                                )))
                            },
                            ..Default::default()
                        });

                cue_list = cue_list.push(entry);
            } else {
                let cue = app.get_cue(entry_idx).unwrap();
                let cue_number = cue_numbers.get(&entry_idx).copied().unwrap_or(0);
                let is_in_group = entry_idx.1.is_some();

                let cue_state = app.audio.cue_state(cue.id);
                let status_icon: Element<app::Message> =
                    match cue_state {
                        Some(false) => {
                            // Playing
                            container(icon_play().size(12).style(|_theme| {
                                iced::widget::text::Style {
                                    color: Some(iced::Color::from_rgb(0.3, 0.85, 0.3)),
                                }
                            }))
                            .width(Length::Fixed(28.0))
                            .align_x(iced::alignment::Horizontal::Center)
                            .align_y(iced::alignment::Vertical::Center)
                            .into()
                        }
                        Some(true) => {
                            // Paused
                            container(icon_pause().size(12).style(|_theme| {
                                iced::widget::text::Style {
                                    color: Some(iced::Color::from_rgb(1.0, 0.75, 0.2)),
                                }
                            }))
                            .width(Length::Fixed(28.0))
                            .align_x(iced::alignment::Horizontal::Center)
                            .align_y(iced::alignment::Vertical::Center)
                            .into()
                        }
                        None => {
                            // Not playing
                            Space::new().width(Length::Fixed(28.0)).into()
                        }
                    };

                let max_handle_width = 25.0;
                let current_handle_width = progress * max_handle_width;
                let slide_offset = (1.0 - progress) * max_handle_width;

                let handle: Element<app::Message> =
                    container(icon_grip_vertical().size(14).style(|_theme| {
                        iced::widget::text::Style {
                            color: Some(iced::Color::from_rgba(1.0, 1.0, 1.0, 0.75)),
                        }
                    }))
                    .width(Length::Fixed(current_handle_width))
                    .center_x(Length::Fixed(max_handle_width))
                    .clip(true)
                    .into();

                let handle_spacing = iced::Padding {
                    left: slide_offset,
                    ..Default::default()
                };

                let handle_area = mouse_area(
                    container(handle)
                        .width(Length::Fixed(handle_column_width))
                        .padding(handle_spacing),
                )
                .on_enter(app::Message::CueHovered(Some(flat_idx)))
                .on_exit(app::Message::CueHovered(None))
                .on_press(app::Message::StartDraggingCue(flat_idx))
                .interaction(if cfg!(target_os = "windows") {
                    iced::mouse::Interaction::default()
                } else {
                    iced::mouse::Interaction::Grab
                });

                let number_label = text(format!("{:02}", cue_number))
                    .size(12)
                    .width(Length::Fixed(30.0))
                    .color(iced::Color::from_rgb(0.6, 0.6, 0.6));

                let indent: f32 = if is_in_group { 16.0 } else { 0.0 };

                let row_content = if is_editing {
                    let note_field: Element<app::Message> = if is_editing_note {
                        text_input("Note...", &cue.note)
                            .on_input(move |note| app::Message::CueNoteChanged(entry_idx, note))
                            .on_submit(app::Message::FinishNoteEdit)
                            .size(12)
                            .width(Length::Fill)
                            .into()
                    } else {
                        let note_label: Element<app::Message> = if cue.note.trim().is_empty() {
                            Space::new().into()
                        } else {
                            text(cue.note.clone()).size(12).into()
                        };

                        button(note_label)
                            .padding([4, 0])
                            .width(Length::Fill)
                            .style(button::text)
                            .on_press(app::Message::NoteClicked(entry_idx))
                            .into()
                    };

                    row![
                        handle_area,
                        number_label,
                        Space::new().width(Length::Fixed(indent)),
                        text_input("Cue name...", &app.editing_name)
                            .on_input(app::Message::RenameInput)
                            .on_submit(app::Message::FinishRename)
                            .size(12)
                            .width(Length::Fill),
                        note_field,
                        status_icon,
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center)
                } else {
                    let note_field: Element<app::Message> = if is_editing_note {
                        text_input("Note...", &cue.note)
                            .on_input(move |note| app::Message::CueNoteChanged(entry_idx, note))
                            .on_submit(app::Message::FinishNoteEdit)
                            .size(12)
                            .width(Length::Fill)
                            .into()
                    } else {
                        let note_label: Element<app::Message> = if cue.note.trim().is_empty() {
                            Space::new().into()
                        } else {
                            text(cue.note.clone()).size(12).into()
                        };

                        button(note_label)
                            .padding([4, 0])
                            .width(Length::Fill)
                            .style(button::text)
                            .on_press(app::Message::NoteClicked(entry_idx))
                            .into()
                    };

                    row![
                        handle_area,
                        number_label,
                        Space::new().width(Length::Fixed(indent)),
                        button(text(cue.name.clone()).size(13))
                            .width(Length::Fill)
                            .padding([4, 0])
                            .style(button::text)
                            .on_press(app::Message::SelectCue(entry_idx)),
                        note_field,
                        status_icon,
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center)
                };

                let entry =
                    container(row_content)
                        .padding([1, 8])
                        .style(move |_theme| container::Style {
                            background: if is_selected {
                                Some(iced::Background::Color(iced::Color::from_rgba(
                                    1.0, 1.0, 1.0, 0.05,
                                )))
                            } else {
                                None
                            },
                            ..Default::default()
                        });

                cue_list = cue_list.push(entry);
            }
        }

        // Add empty clickable space at the bottom for deselecting
        cue_list = cue_list.push(
            mouse_area(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fixed(200.0)),
            )
            .on_press(app::Message::Deselect),
        );

        scrollable(cue_list)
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
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    container(column![
        controls,
        container(rule::horizontal(1)).padding([0, 10]),
        content,
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_theme| container::Style {
        background: Some(iced::Background::Color(iced::Color::from_rgb(
            0.12, 0.12, 0.12,
        ))),
        ..Default::default()
    })
    .into()
}
