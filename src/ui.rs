use std::{cell::{Cell, RefCell}, collections::HashMap, io::{BufRead, BufReader}, process::ChildStdout, rc::Rc, thread};
use evdev::{EventSummary, InputEvent, KeyCode};
use gtk::{Align, ApplicationWindow, CssProvider, Grid, Label, gdk::Display, glib::{self, clone}, prelude::*};
use gtk::{Application};

const APP_ID: &str = "org.eggie.inputoverway";

pub fn start_ui(stream: ChildStdout) -> std::io::Result<()> {
    let app = Application::builder().application_id(APP_ID).build();
    // Wrap the stream in a Cell so `connect_activate` (Fn) can take ownership once
    let stream_cell = Cell::new(Some(stream));
    app.connect_activate(move |app| {
        if let Some(stream) = stream_cell.take() {
            load_css();
            build_ui(app, stream);
        }
    });
    app.run();
    Ok(())
}

fn load_css() {
    let provider = CssProvider::new();
    provider.load_from_string(
        "
        .mainwindow {
            background-color: transparent;
        }
        .keycap {
            background-color: transparent;
            color: #eceff4;
            border: 2px solid #4c566a;
            border-radius: 8px;
            font-weight: bold;
            font-size: 22px;
            min-width: 54px;
            min-height: 54px;
        }
        .keycap.pressed {
            background-color: #341669;
            color: #eceff4;
        }
        ",
    );

    gtk::style_context_add_provider_for_display(
        &Display::default().expect("Could not connect to a display."),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn register_key(
    grid: &Grid,
    key_map: &mut HashMap<KeyCode, Label>,
    code: KeyCode,
    text: &str,
    col: i32,
    row: i32,
) {
    let label = Label::builder()
        .label(text)
        .halign(Align::Center)
        .valign(Align::Center)
        .css_classes(["keycap"])
        .build();

    grid.attach(&label, col, row, 1, 1);
    key_map.insert(code, label);
}


fn build_ui(app: &Application, stream: ChildStdout) {
    let grid = Grid::builder()
        .row_spacing(8)
        .column_spacing(8)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();

    // key code to label object
    let key_map = Rc::new(RefCell::new(HashMap::new()));
    {
        let mut map = key_map.borrow_mut();
        register_key(&grid, &mut map, KeyCode::KEY_W, "W", 1, 0);
        register_key(&grid, &mut map, KeyCode::KEY_A, "A", 0, 1);
        register_key(&grid, &mut map, KeyCode::KEY_S, "S", 1, 1);
        register_key(&grid, &mut map, KeyCode::KEY_D, "D", 2, 1);
    }
    
    let (sender, receiver) = async_channel::unbounded::<(KeyCode, bool)>();
    thread::spawn(move || {
        if let Err(e) = parse_messages(stream, sender) {
            eprintln!("Stream error: {e}");
        }
    });

    glib::spawn_future_local(clone!(
        #[strong]
        key_map,
        async move {
            while let Ok((code, pressed)) = receiver.recv().await {
                if let Some(label) = key_map.borrow().get(&code) {
                    if pressed {
                        label.add_css_class("pressed");
                    } else {
                        label.remove_css_class("pressed");
                    }
                }
            }
        }
    ));

    let window = ApplicationWindow::builder()
        .application(app)
        .title("WASD Overlay")
        .child(&grid)
        .css_classes(["mainwindow"])
        .build();

    window.present();
}


fn parse_messages(
    stream: ChildStdout,
    sender: async_channel::Sender<(KeyCode, bool)>,
) -> std::io::Result<()> {
    let reader = BufReader::new(stream);
    for line in reader.lines().map_while(Result::ok) {
        let parts: Vec<&str> = line.split("||").collect();
        let [_dev_name, event_type, event_code, event_value] = parts.as_slice() else {
            return Err(std::io::Error::other("Got more separators than expected?"));
        };
        let event_type: u16 = event_type.parse().map_err(std::io::Error::other)?;
        let event_code: u16 = event_code.parse().map_err(std::io::Error::other)?;
        let event_value: i32 = event_value.parse().map_err(std::io::Error::other)?;

        let event = InputEvent::new(event_type, event_code, event_value);
        if let EventSummary::Key(_, key, value) = event.destructure() {
            let pressed = match value {
                1 => true,
                0 => false,
                _ => continue,
            };
            if sender.send_blocking((key,pressed)).is_err(){
                break;
            }
        }
    }
    Ok(())
}