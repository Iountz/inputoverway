mod privileged;
mod ui;

use nix::unistd::{Gid, Uid, geteuid, getgid, getppid, getuid, setgid, setuid};
use std::{env, fs, io};
use std::process::{Command, Stdio};

fn main() -> std::io::Result<()> {
    // privileged process (ROOT)
    if env::args().any(|a| a == "--privileged-worker") {
        assert!(geteuid().is_root(), "Worker must run as root");
        assert!(is_spawned_by_self(), "Unauthorized parent process");

        let _ = setgid(Gid::from_raw(0));
        let _ = setuid(Uid::from_raw(0));
        // watcher that closes the evdev reader whenever the ui closes stdin
        // currenly this is the only thing that closes the root app even tho it should be more of a fallback...
        // TODO: implement this better, probably by passing worker instead of the stdin to the ui and doing stuff with that
        std::thread::spawn(|| {
            use std::io::Read;
            let mut buf = [0u8; 1];
            let _ = io::stdin().read(&mut buf);
            std::process::exit(0);
        });

        return privileged::run_privileged_evdev_loop(io::stdout().lock());
    }
    // unprivileged process 
    let exe = env::current_exe()?;
    let mut worker = if geteuid().is_root() {
        let child = Command::new(&exe)
            .arg("--privileged-worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        drop_privileges();
        child
    } else {
        Command::new("pkexec")
            .arg(&exe)
            .arg("--privileged-worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?
    };
    let rx = worker.stdout.take().expect("No worker stdout");

    let res = ui::start_ui(rx);
    res
}
fn drop_privileges() {
    if !getuid().is_root() {
        // Setuid binary: drop back to real UID/GID
        setgid(getgid()).expect("Failed to drop GID");
        setuid(getuid()).expect("Failed to drop UID");
    } else if let (Ok(u), Ok(g)) = (env::var("SUDO_UID"), env::var("SUDO_GID")) {
        // Sudo: drop back to SUDO_UID/SUDO_GID
        setgid(Gid::from_raw(g.parse().unwrap())).expect("Failed to drop GID");
        setuid(Uid::from_raw(u.parse().unwrap())).expect("Failed to drop UID");
    }
}

fn is_spawned_by_self() -> bool {
    let Ok(my_exe) = env::current_exe().and_then(fs::canonicalize) else {
        return false;
    };
    let ppid = getppid().as_raw();
    let parent_exe = fs::read_link(format!("/proc/{ppid}/exe")).ok().and_then(|p| fs::canonicalize(p).ok());

    if parent_exe.as_ref() == Some(&my_exe) {
        return true;
    }

    // If spawned via pkexec, check pkexec's parent (the 4th field in /proc/<pid>/stat)
    if parent_exe.is_some_and(|p| p.ends_with("pkexec")) {
        if let Ok(stat) = fs::read_to_string(format!("/proc/{ppid}/stat")) {
            let gpid = stat.rsplit_once(')').and_then(|(_, s)| s.split_whitespace().nth(1));
            if let Some(gpid) = gpid {
                let gp_exe = fs::read_link(format!("/proc/{gpid}/exe")).ok().and_then(|p| fs::canonicalize(p).ok());
                return gp_exe.as_ref() == Some(&my_exe);
            }
        }
    }
    false
}