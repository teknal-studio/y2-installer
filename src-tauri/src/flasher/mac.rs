//! Running `y2-flash` on a Mac (and any Unix): as a child in its own process
//! group, so that it and anything it starts can be stopped together. A
//! flasher left running in the background blocks the next flash.

use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::{
    device_seen, is_busy_name, outcome, parse_line, BusyProgram, FlashEvent, Flasher, Stopper, PLATFORM,
};
use crate::error::Error;

/// How long a flasher gets to stop by itself before it is killed.
const GRACE: Duration = Duration::from_secs(3);

pub struct MacFlasher {
    program: PathBuf,
    stopper: Stopper,
}

impl MacFlasher {
    /// The flasher shipped inside the app, under its resources folder. The
    /// app never runs one from anywhere else. If it isn't there the build is
    /// broken; a user can't fix that.
    pub fn locate(resources: &Path) -> Result<Self, Error> {
        let program = resources.join("y2-flash").join("y2-flash");
        match std::fs::metadata(&program) {
            Ok(m) if m.is_file() && m.permissions().mode() & 0o111 != 0 => Ok(Self { program, stopper: Stopper::default() }),
            _ => Err(Error::NoFlasher),
        }
    }

    /// A flasher at a path of the caller's choosing.
    pub fn at(program: PathBuf) -> Self {
        Self { program, stopper: Stopper::default() }
    }
}

/// A child in its own process group. Dropping it stops the whole group.
struct Group {
    child: Child,
    reaped: bool,
    /// Told the group's id while the child can still be signalled.
    stopper: Stopper,
}

impl Group {
    fn id(&self) -> i32 {
        self.child.id() as i32
    }

    fn signal(&self, signal: i32) {
        // The group id is the child's pid. It can't have been reused: the
        // child is not reaped until `end`, and until then the id is taken.
        if !self.reaped {
            unsafe { libc::kill(-self.id(), signal) };
        }
    }

    /// Has the child itself exited? Looks without reaping it.
    fn exited(&self) -> bool {
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let r = unsafe {
            libc::waitid(
                libc::P_PID,
                self.id() as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        // nothing to report yet leaves the pid field at zero
        r != 0 || unsafe { info.si_pid() } != 0
    }

    fn wait_for_exit(&self, limit: Duration) -> bool {
        let until = Instant::now() + limit;
        while !self.exited() {
            if Instant::now() >= until {
                return false;
            }
            thread::sleep(Duration::from_millis(20));
        }
        true
    }

    /// Stop everything in the group and collect the child.
    fn end(&mut self) {
        if self.reaped {
            return;
        }
        self.signal(libc::SIGKILL);
        // before the child is collected and its id can be used again
        self.stopper.clear();
        let _ = self.child.wait();
        self.reaped = true;
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        self.end();
    }
}

fn forward(stream: impl Read + Send + 'static, lines: Sender<String>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if lines.send(String::from_utf8_lossy(&buf).into_owned()).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

impl Flasher for MacFlasher {
    fn busy_programs(&self) -> Vec<BusyProgram> {
        let Ok(out) = Command::new("/bin/ps").args(["-axo", "pid=,comm="]).output() else {
            return Vec::new();
        };
        let me = std::process::id() as i32;
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| {
                let (pid, name) = line.trim_start().split_once(' ')?;
                let pid = pid.parse::<i32>().ok()?;
                let name = name.trim();
                (pid != me && is_busy_name(name)).then(|| BusyProgram {
                    name: name.rsplit('/').next().unwrap_or(name).to_string(),
                    pid,
                })
            })
            .collect()
    }

    fn quit(&self, programs: &[BusyProgram]) -> Result<(), Error> {
        let running = self.busy_programs();
        for p in programs {
            if running.contains(p) {
                unsafe { libc::kill(p.pid, libc::SIGTERM) };
            }
        }
        Ok(())
    }

    fn stopper(&self) -> Stopper {
        self.stopper.clone()
    }

    fn flash(
        &self,
        rom: &Path,
        scatter: &str,
        wait: Duration,
        on: &mut dyn FnMut(FlashEvent),
    ) -> Result<(), Error> {
        let child = Command::new(&self.program)
            .arg("--flash-cli")
            .arg(rom)
            .arg(rom.join(scatter))
            .arg(PLATFORM)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Error::NoFlasher,
                _ => Error::Io(e),
            })?;
        let mut group = Group { child, reaped: false, stopper: self.stopper.clone() };
        self.stopper.set(group.id());

        let (tx, lines) = mpsc::channel();
        forward(group.child.stdout.take().expect("piped"), tx.clone());
        forward(group.child.stderr.take().expect("piped"), tx);

        let deadline = Instant::now() + wait;
        let mut found = false;
        let mut result = None;
        loop {
            let line = if found {
                lines.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                match deadline.checked_duration_since(Instant::now()) {
                    Some(left) => lines.recv_timeout(left),
                    None => Err(RecvTimeoutError::Timeout),
                }
            };
            match line {
                Ok(line) => {
                    let Some(event) = parse_line(&line) else { continue };
                    found = found || device_seen(&event);
                    if let FlashEvent::Result { ok, code } = &event {
                        result = Some((*ok, code.clone()));
                    }
                    on(event);
                    if result.is_some() {
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    // Nobody plugged a player in. Ask, then insist.
                    group.signal(libc::SIGTERM);
                    group.wait_for_exit(GRACE);
                    group.end();
                    return Err(Error::Flash("DETECT_TIMEOUT".into()));
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        // It has said its last word, or closed its output. Let it leave by
        // itself, then sweep up whatever it started.
        if !group.wait_for_exit(GRACE) {
            group.signal(libc::SIGTERM);
            group.wait_for_exit(GRACE);
        }
        group.signal(libc::SIGTERM);
        group.end();
        outcome(result)
    }
}
