mod app;
mod audio;
mod ui;

use iced::{Settings, Theme};

pub fn main() -> iced::Result {
    iced::application(
        app::StageEngine::new,
        app::StageEngine::update,
        app::StageEngine::view,
    )
    .title(|_: &_| "StageEngine".into())
    .window(iced::window::Settings {
        size: iced::Size::new(1000.0, 800.0),
        ..Default::default()
    })
    .settings(Settings {
        fonts: vec![lucide_icons::LUCIDE_FONT_BYTES.into()],
        ..Default::default()
    })
    .subscription(|state| state.subscription())
    .theme(|_: &_| Theme::Dark)
    .run()
}
