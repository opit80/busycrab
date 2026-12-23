//! One window per home folder. A later start hands its page to the first one and exits.
use crate::Page;
use crate::service::Event;
use async_channel::Sender;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::HSTRING;

const CLOSE: &str = "close";
const FRONT: &str = "front";

pub struct Instance {
    mutex: HANDLE,
    pipe: String,
}

impl Instance {
    /// `None`: another window is open and has taken the page.
    pub fn acquire(name: &str, page: Option<Page>) -> Option<Self> {
        let pipe = format!(r"\\.\pipe\{name}-app");
        // The other window may be opening or closing right now, so neither step is tried only once.
        for _ in 0..50 {
            // SAFETY: plain calls; the handle is owned by the returned value or closed here.
            unsafe {
                let mutex = CreateMutexW(None, false, &HSTRING::from(format!(r"Local\{name}-app"))).ok()?;
                if GetLastError() != ERROR_ALREADY_EXISTS {
                    return Some(Self { mutex, pipe });
                }
                CloseHandle(mutex).ok();
            }
            if tell(&pipe, page.map_or(FRONT, Page::name)) {
                return None;
            }
            thread::sleep(Duration::from_millis(100));
        }
        None
    }

    /// Reports later starts until this value is dropped.
    pub fn listen(&self, events: Sender<Event>) {
        let pipe = HSTRING::from(&self.pipe);
        thread::spawn(move || {
            // SAFETY: the pipe handle is owned by `server`, which lives as long as the loop.
            unsafe {
                let mode = PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS;
                let handle =
                    CreateNamedPipeW(&pipe, PIPE_ACCESS_INBOUND, mode, PIPE_UNLIMITED_INSTANCES, 0, 64, 0, None);
                if handle.is_invalid() {
                    return;
                }
                let mut server = File::from_raw_handle(handle.0);
                loop {
                    // Fails if the client was faster; its message can be read all the same.
                    ConnectNamedPipe(handle, None).ok();
                    let mut message = [0; 64];
                    let len = server.read(&mut message).unwrap_or(0);
                    DisconnectNamedPipe(handle).ok();
                    match std::str::from_utf8(&message[..len]) {
                        Ok(CLOSE) => return,
                        Ok("") | Err(_) => {}
                        Ok(page) => {
                            events.send_blocking(Event::Open(Page::parse(page))).ok();
                        }
                    }
                }
            }
        });
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        tell(&self.pipe, CLOSE);
        // SAFETY: `acquire` opened this handle and nothing else closes it.
        unsafe { CloseHandle(self.mutex).ok() };
    }
}

fn tell(pipe: &str, message: &str) -> bool {
    let Ok(mut file) = OpenOptions::new().write(true).open(pipe) else { return false };
    let mut pid = 0;
    // SAFETY: the handle is open and `pid` outlives the call.
    unsafe {
        // Windows lets a process take the foreground only if the one that has it agrees.
        if GetNamedPipeServerProcessId(HANDLE(file.as_raw_handle()), &mut pid).is_ok() {
            AllowSetForegroundWindow(pid).ok();
        }
    }
    file.write_all(message.as_bytes()).and_then(|()| file.sync_all()).is_ok()
}
