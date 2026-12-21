#![windows_subsystem = "windows"]

mod app;

fn main() {
    if let Err(error) = app::run() {
        let message = match app::log_error(&error) {
            Ok(()) => error,
            Err(log_error) => format!("{error}\r\n\r\nLogging also failed: {log_error}"),
        };
        app::show_error(&message);
    }
}
