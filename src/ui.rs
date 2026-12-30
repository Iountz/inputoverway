use std::{io::{BufRead, BufReader, Read}, os::unix::net::UnixStream};
use evdev::{EventSummary, InputEvent};
use gtk::{ApplicationWindow, Button, prelude::*};
use gtk::{Application, glib};

const APP_ID: &str = "org.gtk_rs.HelloWorld1";

pub fn start_ui(stream: impl Read) -> std::io::Result<()> {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();

    Ok(())
}
fn build_ui(app: &Application) {
    // Create a button with label and margins
    let button = Button::builder()
        .label("Press me!")
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();

    // Connect to "clicked" signal of `button`
    button.connect_clicked(|button| {
        // Set the label to "Hello World!" after the button has been clicked on
        button.set_label("Hello World!");
    });

    // Create a window
    let window = ApplicationWindow::builder()
        .application(app)
        .title("My GTK App")
        .child(&button)
        .build();

    // Present window
    window.present();
}

fn parse_messages(stream: impl Read) -> std::io::Result<()> {
    let reader = BufReader::new(stream);
    for line in reader.lines().map_while(Result::ok){
        let parts: Vec<&str> = line.split("||").collect();
        let [dev_name, event_type, event_code, event_value] = parts.as_slice() else {
            return Err(std::io::Error::other("Got more separators than expected?"));
        };
        let event_type: u16 = event_type.parse().map_err(std::io::Error::other)?;
        let event_code: u16 = event_code.parse().map_err(std::io::Error::other)?;
        let event_value: i32 = event_value.parse().map_err(std::io::Error::other)?;
        
        let event: InputEvent = InputEvent::new(event_type, event_code, event_value);
        match event.destructure() {
            EventSummary::Key(_,key,1) => {println!("{:?} pressed",key);},
            EventSummary::Key(_,key,0) => {println!("{:?} released",key);},
            EventSummary::RelativeAxis(_,axis,value) => {println!("moved {:?}px in {:?} axis",value,axis);},
            _ => {continue;},
        }
    }
    Ok(())
}
