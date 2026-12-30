use std::{io::{BufRead, BufReader}, os::unix::net::UnixStream};

use evdev::{EventSummary, InputEvent};

pub fn parse_messages(stream: UnixStream) -> std::io::Result<()> {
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
