//! Windows process ownership for the packaged PyInstaller helper.

use std::{
    io::{self, BufRead, BufReader, Read},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    ptr::{null, null_mut},
    sync::{
        Arc, Mutex, Weak,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{
        ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_NO_MORE_FILES, HANDLE,
        INVALID_HANDLE_VALUE, SetLastError,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
        },
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
            QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
        },
        Threading::{
            CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
        },
    },
};

use super::{BusyProgram, FlashEvent, Flasher, PLATFORM, device_seen, outcome, parse_line};
use crate::error::Error;

const POLL: Duration = Duration::from_millis(50);
const GRACE: Duration = Duration::from_secs(3);

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Cancelled,
    Running {
        job: Arc<OwnedHandle>,
        detected: bool,
    },
}

#[derive(Clone, Default)]
pub struct Stopper(Arc<Mutex<State>>);

impl Stopper {
    pub fn stop(&self) {
        self.cancel_waiting();
    }

    /// Returns false if the device has been detected or cancellation failed.
    /// Also covers close requests made just before the helper is launched.
    pub fn cancel_waiting(&self) -> bool {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match &*state {
            State::Running { detected: true, .. } => return false,
            State::Running { job, .. } => {
                if unsafe { TerminateJobObject(job.as_raw_handle(), 1) } == 0 {
                    return false;
                }
            }
            _ => {}
        }
        *state = State::Cancelled;
        true
    }

    fn mark_detected(&self, source_job: &Weak<OwnedHandle>) -> bool {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let State::Running { job, detected } = &mut *state
            && std::ptr::eq(Arc::as_ptr(job), source_job.as_ptr())
        {
            *detected = true;
            return true;
        }
        false
    }

    fn has_detected(&self) -> bool {
        matches!(
            *self.0.lock().unwrap_or_else(|e| e.into_inner()),
            State::Running { detected: true, .. }
        )
    }
}

pub struct WindowsFlasher {
    program: PathBuf,
    stopper: Stopper,
    installed: bool,
}

impl WindowsFlasher {
    pub fn locate(resources: &Path) -> Result<Self, Error> {
        let dir = resources.join("y2-flash");
        let program = dir.join("y2-flash.exe");
        if !program.is_file() || !dir.join("_internal").is_dir() {
            return Err(Error::NoFlasher);
        }
        Ok(Self {
            program,
            stopper: Stopper::default(),
            installed: true,
        })
    }

    pub fn at(program: PathBuf) -> Self {
        Self {
            program,
            stopper: Stopper::default(),
            installed: false,
        }
    }

    fn spawn(&self, rom: &Path, scatter: &str) -> Result<Run, Error> {
        let mut state = self.stopper.0.lock().unwrap_or_else(|e| e.into_inner());
        match &*state {
            State::Cancelled => {
                *state = State::Idle;
                return Err(Error::Flash("CANCELLED".into()));
            }
            State::Running { .. } => return Err(Error::AlreadyRunning),
            State::Idle => {}
        }

        let file = self.program.canonicalize().map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                Error::NoFlasher
            } else {
                e.into()
            }
        })?;
        let job = Arc::new(create_job(self.installed)?);
        let mut child = Command::new(&file)
            .current_dir(file.parent().expect("absolute path to helper"))
            .arg("--flash-cli")
            .arg(rom)
            .arg(rom.join(scatter))
            .arg(PLATFORM)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
            .spawn()?;
        // No child code can run until it belongs to the job. If setup fails,
        // terminate the still-suspended process and reap it.
        let attached =
            unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) };
        let started = if attached == 0 {
            Err(io::Error::last_os_error())
        } else {
            resume(&child)
        };
        if let Err(error) = started {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error.into());
        }
        *state = State::Running {
            job: job.clone(),
            detected: false,
        };
        Ok(Run {
            job,
            child,
            stopper: self.stopper.clone(),
        })
    }
}

fn own(raw: HANDLE) -> io::Result<OwnedHandle> {
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

fn create_job(installed: bool) -> Result<OwnedHandle, Error> {
    // All installed copies share the USB device, including copies running in
    // different logon sessions. Create the named job atomically with that check.
    let name: Vec<u16> = "Global\\studio.teknal.y2-updater.flash"
        .encode_utf16()
        .chain([0])
        .collect();
    let raw = unsafe {
        SetLastError(0);
        CreateJobObjectW(null(), if installed { name.as_ptr() } else { null() })
    };
    let status = io::Error::last_os_error();
    let job = own(raw);
    if installed
        && (status.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32)
            || (job.is_err() && status.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32)))
    {
        return Err(Error::OtherFlasher);
    }
    let job = job?;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let ok = unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(job)
}

/// A newly created suspended process has one thread. std keeps the process
/// handle and closes the initial thread handle, so open that thread by ID.
fn resume(child: &Child) -> io::Result<()> {
    let snapshot = own(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) })?;
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut more = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) };
    while more != 0 {
        if entry.th32OwnerProcessID == child.id() {
            let thread = own(unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) })?;
            if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
                return Err(io::Error::last_os_error());
            }
            return Ok(());
        }
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        more = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) };
    }
    Err(io::Error::other(
        "could not find the suspended flasher thread",
    ))
}

struct Run {
    job: Arc<OwnedHandle>,
    child: Child,
    stopper: Stopper,
}

impl Drop for Run {
    fn drop(&mut self) {
        let mut state = self.stopper.0.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) };
        let _ = self.child.wait();
        let deadline = Instant::now() + GRACE;
        while Instant::now() < deadline {
            let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            let ok = unsafe {
                QueryInformationJobObject(
                    self.job.as_raw_handle(),
                    JobObjectBasicAccountingInformation,
                    (&raw mut info).cast(),
                    size_of_val(&info) as u32,
                    null_mut(),
                )
            };
            if ok == 0 || info.ActiveProcesses == 0 {
                break;
            }
            thread::sleep(POLL);
        }
        *state = State::Idle;
    }
}

enum Output {
    Event(FlashEvent),
    UsbLibraryUnavailable,
}

fn forward(
    stream: impl Read + Send + 'static,
    lines: Sender<Output>,
    stopper: Stopper,
    job: Weak<OwnedHandle>,
) {
    thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buf = Vec::new();
        while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n != 0) {
            let line = String::from_utf8_lossy(&buf);
            let output = if line.starts_with("[LIBUSB] ") && line.trim_end().ends_with(" loaded=0")
            {
                Some(Output::UsbLibraryUnavailable)
            } else {
                parse_line(&line).map(Output::Event)
            };
            buf.clear();
            if let Some(output) = output {
                if matches!(&output, Output::Event(event) if device_seen(event))
                    && !stopper.mark_detected(&job)
                {
                    break;
                }
                if lines.send(output).is_err() {
                    break;
                }
            }
        }
    });
}

impl Flasher for WindowsFlasher {
    fn busy_programs(&self) -> Vec<BusyProgram> {
        Vec::new()
    }

    fn quit(&self, _programs: &[BusyProgram]) -> Result<(), Error> {
        Ok(())
    }

    fn check_available(&self) -> Result<(), Error> {
        let snapshot = own(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) })?;
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
        while more != 0 {
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end])
                .eq_ignore_ascii_case("y2-flash.exe")
            {
                return Err(Error::OtherFlasher);
            }
            more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_NO_MORE_FILES as i32) {
            return Err(error.into());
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
        let mut run = self.spawn(rom, scatter)?;
        let (tx, lines) = mpsc::channel();
        forward(
            run.child.stdout.take().expect("piped stdout"),
            tx.clone(),
            self.stopper.clone(),
            Arc::downgrade(&run.job),
        );
        forward(
            run.child.stderr.take().expect("piped stderr"),
            tx,
            self.stopper.clone(),
            Arc::downgrade(&run.job),
        );

        let deadline = Instant::now() + wait;
        let mut result = None;
        let mut exited_at = None;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let interval = if self.stopper.has_detected() || remaining.is_zero() {
                POLL
            } else {
                remaining.min(POLL)
            };
            match lines.recv_timeout(interval) {
                Ok(Output::UsbLibraryUnavailable) => {
                    if self.stopper.cancel_waiting() {
                        return Err(Error::Flash("USB_LIBRARY_UNAVAILABLE".into()));
                    }
                }
                Ok(Output::Event(event)) => {
                    if let FlashEvent::Result { ok, code } = &event {
                        result = Some((*ok, code.clone()));
                    }
                    on(event);
                    if result.is_some() {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    if run.child.try_wait()?.is_some() {
                        if exited_at.get_or_insert_with(Instant::now).elapsed() >= GRACE {
                            break;
                        }
                    }
                }
            }
            if exited_at.is_none() && Instant::now() >= deadline && self.stopper.cancel_waiting() {
                return Err(Error::Flash("DETECT_TIMEOUT".into()));
            }
        }
        if self.stopper.has_detected() && result.is_none() && exited_at.is_none() {
            // The helper may close its streams before it exits. Once the
            // device is detected, a missing result must never cut a write short.
            run.child.wait()?;
        } else if result.is_some() {
            let until = Instant::now() + GRACE;
            while run.child.try_wait()?.is_none() && Instant::now() < until {
                thread::sleep(POLL);
            }
        }
        outcome(result)
    }
}
