#[cfg(test)]
mod tests {
    use iced::widget::{button, slider};
    use iced::Application;

    #[test]
    fn ui_compiles() {
        struct TestApp;
        impl Application for TestApp {
            type Executor = iced::executor::Default;
            type Message = ();
            type Flags = ();
            type Theme = iced::Theme;

            fn new(_flags: Self::Flags) -> (Self, iced::Command<Self::Message>) {
                (TestApp, iced::Command::none())
            }
            fn title(&self) -> String {
                "Test".into()
            }
            fn update(&mut self, _msg: Self::Message) -> iced::Command<Self::Message> {
                iced::Command::none()
            }
            fn view(&self) -> iced::Element<'_, Self::Message> {
                button("Click").on_press(()).into()
            }
        }

        TestApp::new(()).0; // instantiate
    }
}
