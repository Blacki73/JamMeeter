use crate::app::{App, Message};

mod app;
mod components;
mod engine;
mod message;
mod models;
mod state;
mod utils;

fn main() -> iced::Result {
    iced::application(App::init, App::update, App::view)
        .title("Mixer")
        .theme(App::theme)
        .run()
}
