//! A program that believes it has a console window. Windows turns what it does there into text with marks, see `vt`.
use crate::ui::win;
use std::{sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, Ordering::SeqCst}, mpsc::{Sender, channel}}, time::Duration};
use windows::{
    Win32::{Foundation::*, Security::TOKEN_QUERY, Storage::FileSystem::{ReadFile, WriteFile}, System::{Console::*, Environment::*, Pipes::CreatePipe, Threading::*}},
    core::{HSTRING, PCWSTR, PWSTR, Result},
};

/// What was written and not yet shown. The program waits when there is too much of it.
#[derive(Default)]
pub struct Inbox { pub data: Mutex<Vec<u8>>, room: Condvar }
const FULL: usize = 2 << 20;
impl Inbox { pub fn take(&self) -> Vec<u8> { let l = self.data.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default(); self.room.notify_all(); l } }

struct Handle(HANDLE);
unsafe impl Send for Handle {}
impl Drop for Handle { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
pub struct Pty { console: HPCON, to: Option<Sender<Vec<u8>>>, pub inbox: Arc<Inbox>, pub id: u32, ended: Arc<AtomicBool> }

/// As a new program from Start would get it, with what was installed since we started, and `more`
fn surroundings(more: &[(&str, &str)]) -> Vec<u16> {
    let mut l: Vec<(String, String)> = vec![];
    unsafe {
        let (mut t, mut p) = (HANDLE::default(), std::ptr::null_mut());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_ok() {
            let t = Handle(t);
            if CreateEnvironmentBlock(&mut p, Some(t.0), false).is_ok() {
                let mut at = p as *const u16;
                loop { let s = PCWSTR(at).to_string().unwrap_or_default(); let n = PCWSTR(at).as_wide().len(); if n == 0 { break; } at = at.add(n + 1); if let Some((k, v)) = s.get(1..).and_then(|r| r.split_once('=')).map(|(k, v)| (format!("{}{k}", &s[..1]), v.to_string())) { l.push((k, v)); } }
                let _ = DestroyEnvironmentBlock(p);
            }
        }
    }
    if l.is_empty() { l = std::env::vars().collect(); }
    for (k, v) in more { l.retain(|x| !x.0.eq_ignore_ascii_case(k)); l.push((k.to_string(), v.to_string())); }
    l.sort_by_key(|x| x.0.to_uppercase());
    let mut b: Vec<u16> = l.iter().flat_map(|(k, v)| format!("{k}={v}\0").encode_utf16().collect::<Vec<_>>()).collect();
    b.push(0);
    b
}

impl Pty {
    /// `tell` gets `said` when there is something new, and `ends` with the exit code in w. l: `number`.
    pub fn new(command: &str, folder: &str, more: &[(&str, &str)], (w, h): (usize, usize), tell: HWND, said: u32, ends: u32, number: isize) -> Result<Pty> {
        unsafe {
            let (mut in_read, mut in_write, mut out_read, mut out_write) = Default::default();
            CreatePipe(&mut in_read, &mut in_write, None, 0)?;
            let (in_read, in_write) = (Handle(in_read), Handle(in_write));
            CreatePipe(&mut out_read, &mut out_write, None, 0)?;
            let (out_read, out_write) = (Handle(out_read), Handle(out_write));
            let console = CreatePseudoConsole(COORD { X: w as i16, Y: h as i16 }, in_read.0, out_write.0, 0)?;
            drop((in_read, out_write));

            let mut size = 0;
            let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
            let mut room = vec![0usize; size.div_ceil(size_of::<usize>())];
            let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr() as _);
            InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)?;
            UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize, Some(console.0 as _), size_of::<HPCON>(), None, None)?;
            let mut start = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
            start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
            // Or it would write into the console we may have been started from
            start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            let (mut line, around, at, mut p) = (command.encode_utf16().chain([0]).collect::<Vec<u16>>(), surroundings(more), HSTRING::from(folder), PROCESS_INFORMATION::default());
            let r = CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT, Some(around.as_ptr() as _), if folder.is_empty() { PCWSTR::null() } else { PCWSTR(at.as_ptr()) }, &start.StartupInfo, &mut p);
            DeleteProcThreadAttributeList(list);
            if let Err(e) = r { ClosePseudoConsole(console); return Err(e); }
            let _ = CloseHandle(p.hThread);

            let (inbox, ended, me) = (Arc::new(Inbox::default()), Arc::new(AtomicBool::new(false)), tell.0 as isize);
            let (i, e) = (inbox.clone(), ended.clone());
            let small = |name: &str| std::thread::Builder::new().name(name.into()).stack_size(256 << 10);
            let _ = small("term out").spawn(move || {
                let from = out_read;
                let mut b = vec![0u8; 64 << 10];
                loop {
                    let mut n = 0;
                    if ReadFile(from.0, Some(&mut b), Some(&mut n), None).is_err() || n == 0 { break; }
                    let Ok(mut d) = i.data.lock() else { break };
                    while d.len() > FULL && !e.load(SeqCst) { let Ok(r) = i.room.wait_timeout(d, Duration::from_millis(200)) else { return }; d = r.0; }
                    let first = d.is_empty();
                    d.extend_from_slice(&b[..n as usize]);
                    drop(d);
                    if first { win::post(HWND(me as _), said, 0, number); }
                }
            });
            // Its own thread, because a program that does not read lets it wait
            let (to, from) = channel::<Vec<u8>>();
            let _ = small("term in").spawn(move || { let to = in_write; while let Ok(d) = from.recv() { let mut l = &d[..]; while !l.is_empty() { let mut n = 0; if WriteFile(to.0, Some(l), Some(&mut n), None).is_err() || n == 0 { return; } l = &l[n as usize..]; } } });
            let process = Handle(p.hProcess);
            let _ = small("term end").spawn(move || { let p = process; WaitForSingleObject(p.0, INFINITE); let mut c = 0; let _ = GetExitCodeProcess(p.0, &mut c); /* what it wrote last comes first */ std::thread::sleep(Duration::from_millis(60)); win::post(HWND(me as _), ends, c as usize, number); });
            Ok(Pty { console, to: Some(to), inbox, id: p.dwProcessId, ended })
        }
    }
    pub fn send(&self, d: impl Into<Vec<u8>>) { let d = d.into(); if !d.is_empty() && let Some(t) = &self.to { let _ = t.send(d); } }
    pub fn resize(&self, w: usize, h: usize) { unsafe { let _ = ResizePseudoConsole(self.console, COORD { X: w as i16, Y: h as i16 }); } }
}
impl Drop for Pty {
    fn drop(&mut self) {
        self.ended.store(true, SeqCst);
        self.inbox.room.notify_all();
        self.to = None;
        // Waits for the programs in it, on older versions of Windows
        let c = self.console.0;
        std::thread::spawn(move || unsafe { ClosePseudoConsole(HPCON(c)) });
    }
}
