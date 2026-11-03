use iced::widget::{column, container, text};
use iced::{Element, Length, Task, Theme};

use crate::components::top_bar::{
    self,
    TopBarMessage,
    TopBarState,
};

// Newly added components for active panels
use crate::components::eqpanel;
use crate::components::dynpanel;
use crate::components::window_controls::WindowControlMessage;

#[derive(Debug, Clone)]
pub enum Message {
    TopBar(TopBarMessage),

    /// Ergebnis der initialen Autostart-Abfrage.
    AutostartLoaded(bool),

    /// Ergebnis einer Änderung der Autostart-Einstellung.
    AutostartChanged(Result<bool, String>),

    /// Ergebnis der Änderung des Standard-Audioausgangs.
    DefaultOutputChanged(Result<bool, String>),
}

pub struct App {
    pub top_bar: TopBarState,
    pub settings_open: bool,

    /// Fehlermeldung für fehlgeschlagene Systemoperationen.
    pub error: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            top_bar: TopBarState::default(),
            settings_open: false,
            error: None,
        }
    }
}

impl App {
    /// Initialisiert den App-Zustand und lädt die Autostart-Einstellung.
    pub fn init() -> (Self, Task<Message>) {
        let app = Self::default();

        // TODO: Durch den echten Autostart-Service ersetzen.
        //
        // Beispiel:
        // let task = Task::perform(
        //     crate::services::autostart::get_autostart(),
        //     Message::AutostartLoaded,
        // );

        (app, Task::none())
    }

    /// Verarbeitet App-Nachrichten und liefert optionale Folge-Tasks.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TopBar(message) => {
                self.update_top_bar(message)
            }

            Message::AutostartLoaded(enabled) => {
                self.top_bar.autostart = enabled;
                Task::none()
            }

            Message::AutostartChanged(result) => {
                match result {
                    Ok(enabled) => {
                        self.top_bar.autostart = enabled;
                        self.error = None;
                    }
                    Err(error) => {
                        self.error = Some(error);
                    }
                }

                Task::none()
            }

            Message::DefaultOutputChanged(result) => {
                match result {
                    Ok(enabled) => {
                        self.top_bar.take_default_output = enabled;
                        self.error = None;
                    }
                    Err(error) => {
                        self.error = Some(error);
                    }
                }

                Task::none()
            }
        }
    }

    fn update_top_bar(
        &mut self,
        message: TopBarMessage,
    ) -> Task<Message> {
        match message {
            TopBarMessage::ProfilePressed => {
                // TODO: Profil-Auswahl öffnen.
                Task::none()
            }

            TopBarMessage::ToggleDefaultOutput => {
                let desired = !self.top_bar.take_default_output;

                // TODO: Audio-Service anbinden.
                //
                // Wichtig: Den Zustand erst nach erfolgreicher
                // Ausführung über DefaultOutputChanged aktualisieren.
                let _ = desired;

                Task::none()
            }

            TopBarMessage::ToggleAutostart => {
                let desired = !self.top_bar.autostart;

                // TODO: Autostart-Service anbinden.
                //
                // Die Oberfläche wird erst nach erfolgreicher
                // Ausführung über AutostartChanged aktualisiert.
                let _ = desired;

                Task::none()
            }

            TopBarMessage::OpenSettings => {
                self.settings_open = true;
                Task::none()
            }

            TopBarMessage::Window(window_message) => {
                self.update_window_controls(window_message)
            }
        }
    }

    fn update_window_controls(
        &mut self,
        message: WindowControlMessage,
    ) -> Task<Message> {
        match message {
            WindowControlMessage::Minimize => {
                // TODO: Fenster minimieren.
                Task::none()
            }

            WindowControlMessage::ToggleMaximize => {
                // TODO: Fenster maximieren bzw. wiederherstellen.
                Task::none()
            }

            WindowControlMessage::Close => {
                // TODO: Fenster schließen oder in den Tray minimieren.
                Task::none()
            }
        }
    }

    /// Baut die Benutzeroberfläche.
    pub fn view(&self) -> Element<'_, Message> {
        let top_bar = top_bar::view(&self.top_bar)
            .map(Message::TopBar);

        let main_content: Element<'_, Message> =
            if self.settings_open {
                container(
                    text("Audio settings")
                        .size(18),
                )
                .padding(24)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            } else {
                column![
                    eqpanel::view(),
                    dynpanel::view(),
                ]
                .spacing(10)
                .padding(24)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            };

        let content = column![
            top_bar,
            main_content,
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub fn theme(&self) -> Theme {
        Theme::Dark
    }
}
