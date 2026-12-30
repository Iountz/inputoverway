mod privileged;
mod ui;

use nix::unistd::{fork, setgid, setuid, ForkResult, Gid, Uid};
use std::env;
use std::os::unix::net::UnixStream;
use std::process;

fn main() -> std::io::Result<()> {
    let (mut parent_sock, child_sock) = UnixStream::pair()?;

    match unsafe { fork() } {
        Ok(ForkResult::Parent { child: _ }) => {
            // privileged process (ROOT)
            drop(child_sock);
            privileged::run_privileged_evdev_loop(&mut parent_sock)?;
        }
        Ok(ForkResult::Child) => {
            // unprivileged process 
            drop(parent_sock);
            drop_privileges();
            ui::parse_messages(child_sock)?;
        }
        Err(err) => {
            eprintln!("Fork failed: {}", err);
            process::exit(1);
        }
    }
    Ok(())
}
fn drop_privileges() {
    let uid: u32 = env::var("SUDO_UID")
        .expect("No SUDO_UID")
        .parse()
        .expect("Invalid SUDO_UID");

    let gid: u32 = env::var("SUDO_GID")
        .expect("No SUDO_GID")
        .parse()
        .expect("Invalid SUDO_GID");

    setgid(Gid::from_raw(gid)).expect("Failed to drop GID");
    setuid(Uid::from_raw(uid)).expect("Failed to drop UID");
}