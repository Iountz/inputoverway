use std::{io::{ErrorKind, Write}};
use nix::{poll::PollTimeout, sys::epoll::{ Epoll, EpollCreateFlags, EpollEvent, EpollFlags}};

pub fn run_privileged_evdev_loop(mut stream: impl Write) -> std::io::Result<()>{
    let mut devices: Vec<evdev::Device> = evdev::enumerate().map(|(_,dev)|dev).collect();
    let epoll = Epoll::new(EpollCreateFlags::EPOLL_CLOEXEC)?;

    for (idx, dev) in devices.iter().enumerate() {
        dev.set_nonblocking(true)?;
        epoll.add(dev, EpollEvent::new(EpollFlags::EPOLLIN, idx as u64))?;
    }
    let mut events = vec![EpollEvent::empty(); devices.len()];
    loop {
        let ready = match epoll.wait(&mut events, PollTimeout::NONE){
            Ok(n) => n,
            Err(nix::errno::Errno::EINTR) => continue, // we dont care about intrerupts
            Err(e) => return Err(e.into()),
        };

        for event in &events[..ready] {
            let dev = &mut devices[event.data() as usize];
            let dev_name = dev.name().unwrap_or("Unnamed").to_string();
            loop{
                match dev.fetch_events() {
                    Ok(ittr) => {
                        for ev in ittr {
                            let msg = format!(
                                "{}||{}||{}||{}\n",
                                dev_name,
                                ev.event_type().0,
                                ev.code(),
                                ev.value()
                            );
                            // TODO: better error-checking overall? 
                            // maybe will rework this a little while not changing much..
                            if stream.write_all(msg.as_bytes()).is_err(){
                                return Ok(());
                            }
                            stream.flush()?;
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e),
                }
            }
        }
    }
}
