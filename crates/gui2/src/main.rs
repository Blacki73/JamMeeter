mod app;
mod components;
mod engine;
mod message;
mod models;
mod state;
mod utils;

use crate::app::App;
use crate::components::strip_rack;

fn main() -> iced::Result {
    let (strips, buses, _devices) = App::demo_data();

    let size = strip_rack::desired_size(&strips, &buses);

    iced::application(App::init, App::update, App::view)
        .title("LinuxMeeter")
        .theme(App::theme)
        .subscription(App::subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(size.width, size.height + 104.0),
            ..Default::default()
        })
        .run()
}
