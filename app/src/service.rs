//! Everything that touches files, pipes and processes. It runs on its own threads and reports to
//! the window through a channel.
use crate::Page;
use crate::model::{Check, Panel, Stats, parse_checks, parse_panel, parse_stats};
use crate::paths;
use async_channel::Sender;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Foundation::ERROR_PIPE_BUSY;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Globalization::LCIDToLocaleName;
use windows::Win32::System::Pipes::WaitNamedPipeW;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::core::HSTRING;

const POLL: Duration = Duration::from_millis(400);

pub enum Event {
    Panel(Box<Panel>),
    Stats(Box<Stats>),
    /// The service was started or stopped.
    Running(bool),
    /// Every command sent so far has been handled.
    Idle,
    /// `None`: the troubleshooter could not run.
    Checks(Option<Vec<Check>>),
    /// A second start of the app.
    Open(Option<Page>),
}

enum Job {
    Command(String),
    Doctor,
    Finish(mpsc::Sender<()>),
}

#[derive(Clone)]
pub struct Service {
    jobs: mpsc::Sender<Job>,
    events: Sender<Event>,
}

impl Service {
    pub fn start(events: Sender<Event>) -> Self {
        let home = paths::home();
        let pipe = format!(r"\\.\pipe\{}", paths::pipe_name(&home));
        let (jobs, queue) = mpsc::channel();
        let service = Self { jobs, events: events.clone() };
        thread::spawn({
            let pipe = pipe.clone();
            move || work(&queue, &pipe, &events)
        });
        thread::spawn({
            let service = service.clone();
            move || service.watch(&home, &pipe)
        });
        service
    }

    /// Commands reach the service one by one, in this order.
    pub fn send(&self, command: impl Into<String>) {
        self.jobs.send(Job::Command(command.into())).ok();
    }

    /// Waits until the commands sent so far have arrived; without the service each takes a second or more.
    pub fn finish(&self, limit: Duration) {
        let (done, wait) = mpsc::channel();
        if self.jobs.send(Job::Finish(done)).is_ok() {
            wait.recv_timeout(limit).ok();
        }
    }

    pub fn doctor(&self) {
        self.jobs.send(Job::Doctor).ok();
    }

    /// Only takes notes: the second value returns the commands since the last call.
    #[cfg(test)]
    pub fn fake() -> (Self, impl Fn() -> Vec<String>) {
        let (jobs, queue) = mpsc::channel();
        let sent = move || {
            let name = |job| match job {
                Job::Command(command) => Some(command),
                Job::Doctor => Some("doctor".into()),
                Job::Finish(_) => None,
            };
            queue.try_iter().filter_map(name).collect()
        };
        (Self { jobs, events: async_channel::unbounded().0 }, sent)
    }

    fn watch(&self, home: &std::path::Path, pipe: &str) {
        let mut state = Watched::new(home.join("state.json"));
        let mut stats = Watched::new(home.join("stats.json"));
        let mut was = None;
        loop {
            let now = running(pipe);
            if was != Some(now) {
                if was == Some(true) {
                    // The last state.json still says the card is live; this has it rewritten.
                    self.send("app");
                }
                was = Some(now);
                self.events.send_blocking(Event::Running(now)).ok();
            }
            let panel = state.changed(parse_panel).map(|p| Event::Panel(p.into()));
            let stats = stats.changed(parse_stats).map(|s| Event::Stats(s.into()));
            for event in panel.into_iter().chain(stats) {
                if self.events.send_blocking(event).is_err() {
                    return;
                }
            }
            thread::sleep(POLL);
        }
    }
}

struct Watched {
    path: PathBuf,
    seen: Option<(SystemTime, u64)>,
}

impl Watched {
    fn new(path: PathBuf) -> Self {
        Self { path, seen: None }
    }

    /// The new content, if the file changed. A file caught half written is read again next time.
    fn changed<T>(&mut self, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
        let meta = fs::metadata(&self.path).ok()?;
        let stamp = (meta.modified().ok()?, meta.len());
        if self.seen == Some(stamp) {
            return None;
        }
        let value = parse(&fs::read_to_string(&self.path).ok()?)?;
        self.seen = Some(stamp);
        Some(value)
    }
}

/// Asks for the pipe without connecting, so the service is not disturbed.
fn running(pipe: &str) -> bool {
    // SAFETY: the string outlives the call.
    unsafe { WaitNamedPipeW(&HSTRING::from(pipe), 1) }.as_bool()
        || io::Error::last_os_error().kind() != io::ErrorKind::NotFound
}

fn work(queue: &mpsc::Receiver<Job>, pipe: &str, events: &Sender<Event>) {
    let mut busy = false;
    loop {
        let job = match queue.try_recv() {
            Ok(job) => job,
            Err(_) => {
                if std::mem::take(&mut busy) {
                    events.send_blocking(Event::Idle).ok();
                }
                let Ok(job) = queue.recv() else { return };
                job
            }
        };
        match job {
            Job::Command(command) => {
                busy = true;
                if deliver(pipe, &command).is_err() {
                    // Claude is closed: the command line tool edits the settings file itself.
                    cli(&["send", &command]).status().ok();
                }
            }
            // It takes seconds, and commands should not wait for it.
            Job::Doctor => {
                let events = events.clone();
                thread::spawn(move || {
                    let output = cli(&["doctor", "--json"]).stdout(Stdio::piped()).output();
                    let checks = output.ok().and_then(|o| parse_checks(&String::from_utf8_lossy(&o.stdout)));
                    events.send_blocking(Event::Checks(checks)).ok();
                });
            }
            Job::Finish(done) => {
                done.send(()).ok();
            }
        }
    }
}

fn deliver(pipe: &str, command: &str) -> io::Result<()> {
    let start = Instant::now();
    let mut file = loop {
        match OpenOptions::new().read(true).write(true).open(pipe) {
            Err(e)
                if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) && start.elapsed() < Duration::from_secs(2) =>
            {
                thread::sleep(Duration::from_millis(30));
            }
            other => break other?,
        }
    };
    // The service greets with its pid; no greeting means it is shutting down.
    if file.read(&mut [0; 32])? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    file.write_all(command.as_bytes())?;
    file.sync_all() // returns once the service has read it
}

/// `node <root>/src/cli.ts …` without a console window.
fn cli(args: &[&str]) -> Command {
    let mut command = Command::new(paths::node());
    command
        .arg(paths::root().join("src").join("cli.ts"))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0);
    if let Some(lang) = display_language() {
        command.env("BUSYCRAB_LANG", lang);
    }
    command
}

/// The Windows display language, which the tray passes to the service in the same variable.
fn display_language() -> Option<String> {
    let mut name = [0; 85];
    // SAFETY: the buffer outlives the call, which writes at most its length.
    let len = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage().into(), Some(&mut name), 0) };
    (len > 1).then(|| String::from_utf16_lossy(&name[..len as usize - 1]))
}
