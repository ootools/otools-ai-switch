//! Native pseudo terminals for official interactive login CLIs. No shell, no user console.
use std::io;
#[cfg(windows)]
use std::time::Duration;
use tokio::{fs::File, process::Command};
#[cfg(unix)]
pub(super) struct TerminalChild {
    child: tokio::process::Child,
    _input: std::fs::File,
}
#[cfg(unix)]
pub(super) fn spawn(command: &mut Command) -> io::Result<(TerminalChild, File)> {
    use std::{os::fd::FromRawFd, process::Stdio};
    let (mut master, mut slave) = (-1, -1);
    let mut size = libc::winsize {
        ws_row: 80,
        ws_col: 4096,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: openpty initializes two owned descriptors; all pointer targets remain valid.
    if unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    let master = unsafe { std::fs::File::from_raw_fd(master) };
    let slave = unsafe { std::fs::File::from_raw_fd(slave) };
    command
        .stdin(Stdio::from(slave.try_clone()?))
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave))
        .process_group(0)
        .kill_on_drop(true);
    let child = command.spawn()?;
    let input = master.try_clone()?;
    Ok((
        TerminalChild {
            child,
            _input: input,
        },
        File::from_std(master),
    ))
}
#[cfg(unix)]
impl TerminalChild {
    pub(super) async fn wait(&mut self) -> io::Result<bool> {
        Ok(self.child.wait().await?.success())
    }
    pub(super) async fn close(&mut self, kill: bool) -> io::Result<()> {
        if kill && self.child.try_wait()?.is_none() {
            if let Some(pid) = self.child.id() {
                unsafe {
                    libc::kill(-(pid as i32), libc::SIGKILL);
                }
            }
            let _ = self.child.kill().await;
        }
        let _ = self.child.wait().await;
        Ok(())
    }
}
#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        collections::BTreeMap,
        ffi::{c_void, OsStr, OsString},
        os::windows::{
            ffi::OsStrExt,
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
        },
    };
    use windows_sys::Win32::{
        Foundation::{HANDLE, STILL_ACTIVE},
        System::{
            Console::{ClosePseudoConsole, CreatePseudoConsole, COORD, HPCON},
            Pipes::CreatePipe,
            Threading::*,
        },
    };
    pub(super) struct Console(Option<HPCON>);
    impl Drop for Console {
        fn drop(&mut self) {
            if let Some(console) = self.0.take() {
                unsafe { ClosePseudoConsole(console) }
            }
        }
    }
    pub(in super::super) struct TerminalChild {
        process: OwnedHandle,
        console: Console,
        _input: std::fs::File,
        closing: Option<tokio::task::JoinHandle<()>>,
    }
    fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
        let (mut read, mut write) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: pointers initialize distinct owned, non-inheritable pipe handles.
        if unsafe { CreatePipe(&mut read, &mut write, std::ptr::null(), 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe {
            (
                OwnedHandle::from_raw_handle(read),
                OwnedHandle::from_raw_handle(write),
            )
        })
    }
    fn wide(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain(Some(0)).collect()
    }
    fn quote(text: &OsStr) -> Vec<u16> {
        let mut out = vec![b'"' as u16];
        let mut slashes = 0;
        for unit in text.encode_wide() {
            if unit == b'\\' as u16 {
                slashes += 1;
                continue;
            }
            if unit == b'"' as u16 {
                out.extend(std::iter::repeat_n(b'\\' as u16, slashes * 2 + 1));
            } else {
                out.extend(std::iter::repeat_n(b'\\' as u16, slashes));
            }
            slashes = 0;
            out.push(unit);
        }
        out.extend(std::iter::repeat_n(b'\\' as u16, slashes * 2));
        out.push(b'"' as u16);
        out
    }
    fn environment(command: &std::process::Command) -> Vec<u16> {
        let mut env: BTreeMap<String, (OsString, OsString)> = std::env::vars_os()
            .map(|(k, v)| (k.to_string_lossy().to_uppercase(), (k, v)))
            .collect();
        for (key, value) in command.get_envs() {
            let index = key.to_string_lossy().to_uppercase();
            if let Some(value) = value {
                env.insert(index, (key.to_owned(), value.to_owned()));
            } else {
                env.remove(&index);
            }
        }
        let mut block = Vec::new();
        for (_, (key, value)) in env {
            block.extend(key.encode_wide());
            block.push(b'=' as u16);
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);
        if block.len() == 1 {
            block.push(0);
        }
        block
    }
    pub(in super::super) fn spawn(command: &mut Command) -> io::Result<(TerminalChild, File)> {
        let (input_read, input_write) = pipe()?;
        let (output_read, output_write) = pipe()?;
        let mut console = 0;
        // SAFETY: synchronous pipe endpoints remain alive through CreatePseudoConsole.
        let result = unsafe {
            CreatePseudoConsole(
                COORD { X: 4096, Y: 80 },
                input_read.as_raw_handle() as HANDLE,
                output_write.as_raw_handle() as HANDLE,
                0,
                &mut console,
            )
        };
        if result < 0 {
            return Err(io::Error::from_raw_os_error(result));
        }
        let console = Console(Some(console));
        drop(input_read);
        drop(output_write);
        let mut bytes = 0;
        unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut bytes) };
        if bytes == 0 {
            return Err(io::Error::last_os_error());
        }
        // u128 gives native alignment for the opaque attribute-list allocation.
        let mut storage = vec![0u128; bytes.div_ceil(std::mem::size_of::<u128>())];
        let list = storage.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;
        if unsafe { InitializeProcThreadAttributeList(list, 1, 0, &mut bytes) } == 0 {
            return Err(io::Error::last_os_error());
        }
        struct Attributes(LPPROC_THREAD_ATTRIBUTE_LIST);
        impl Drop for Attributes {
            fn drop(&mut self) {
                unsafe { DeleteProcThreadAttributeList(self.0) }
            }
        }
        let attributes = Attributes(list);
        if unsafe {
            UpdateProcThreadAttribute(
                attributes.0,
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                console.0.unwrap() as *const c_void,
                std::mem::size_of::<HPCON>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let command = command.as_std();
        let application = wide(command.get_program());
        let mut line = quote(command.get_program());
        for arg in command.get_args() {
            line.push(b' ' as u16);
            line.extend(quote(arg));
        }
        line.push(0);
        let environment = environment(command);
        let cwd = command.get_current_dir().map(|p| wide(p.as_os_str()));
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
        // Prevent the child from inheriting redirected parent std handles instead of the PTY.
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.lpAttributeList = attributes.0;
        let mut info = PROCESS_INFORMATION::default();
        // SAFETY: all UTF-16 buffers and the attribute list live until CreateProcessW returns.
        if unsafe {
            CreateProcessW(
                application.as_ptr(),
                line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                environment.as_ptr() as *const c_void,
                cwd.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
                &startup.StartupInfo,
                &mut info,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let process = unsafe { OwnedHandle::from_raw_handle(info.hProcess) };
        drop(unsafe { OwnedHandle::from_raw_handle(info.hThread) });
        Ok((
            TerminalChild {
                process,
                console,
                _input: input_write.into(),
                closing: None,
            },
            File::from_std(output_read.into()),
        ))
    }
    impl TerminalChild {
        pub(in super::super) async fn wait(&mut self) -> io::Result<bool> {
            loop {
                let mut code = 0;
                if unsafe { GetExitCodeProcess(self.process.as_raw_handle() as HANDLE, &mut code) }
                    == 0
                {
                    return Err(io::Error::last_os_error());
                }
                if code != STILL_ACTIVE as u32 {
                    return Ok(code == 0);
                }
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        }
        pub(in super::super) async fn close(&mut self, kill: bool) -> io::Result<()> {
            if kill {
                unsafe { TerminateProcess(self.process.as_raw_handle() as HANDLE, 1) };
            }
            let _ = self.wait().await?;
            if let Some(console) = self.console.0.take() {
                self.closing = Some(tokio::task::spawn_blocking(move || unsafe {
                    ClosePseudoConsole(console)
                }));
            }
            if let Some(closing) = self.closing.as_mut() {
                closing.await.map_err(io::Error::other)?;
            }
            self.closing = None;
            Ok(())
        }
    }
    impl Drop for TerminalChild {
        fn drop(&mut self) {
            unsafe { TerminateProcess(self.process.as_raw_handle() as HANDLE, 1) };
            if let Some(console) = self.console.0.take() {
                std::thread::spawn(move || unsafe { ClosePseudoConsole(console) });
            }
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn windows_arguments_preserve_spaces_quotes_and_trailing_slashes() {
            let quoted = |s: &str| String::from_utf16(&quote(OsStr::new(s))).unwrap();
            assert_eq!(quoted("path with spaces"), "\"path with spaces\"");
            assert_eq!(quoted("a\"b"), "\"a\\\"b\"");
            assert_eq!(quoted("trailing\\"), "\"trailing\\\\\"");
        }
    }
}
#[cfg(windows)]
pub(super) use windows::{spawn, TerminalChild};

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    #[test]
    #[ignore = "synthetic subprocess fixture, never authorizes a real account"]
    fn terminal_fixture_child() {
        if std::env::var("AI_SWITCH_PTY_FIXTURE").as_deref() != Ok("1") {
            return;
        }
        use std::io::IsTerminal;
        assert!(
            std::io::stdin().is_terminal(),
            "interactive CLI requires a terminal stdin"
        );
        assert!(
            std::io::stdout().is_terminal(),
            "interactive CLI requires a terminal stdout"
        );
        println!("TTY_FIXTURE_OK");
        println!("https://claude.ai/oauth/authorize?state=synthetic");
        println!("sk-ant-oat01-fixture_abcdefghijklmnopqrstuvwxyz123456");
    }
    #[tokio::test]
    async fn child_observes_real_terminal_and_cleanup_releases_the_terminal_session() {
        let mut command = tokio::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["terminal_fixture_child", "--ignored", "--nocapture"])
            .env("AI_SWITCH_PTY_FIXTURE", "1");
        let (mut child, mut output) = spawn(&mut command).unwrap();
        let read = tokio::spawn(async move {
            let mut bytes = Vec::new();
            let _ = output.read_to_end(&mut bytes).await;
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let success = tokio::time::timeout(std::time::Duration::from_secs(10), child.wait())
            .await
            .unwrap()
            .unwrap();
        child.close(false).await.unwrap();
        let text = tokio::time::timeout(std::time::Duration::from_secs(5), read)
            .await
            .unwrap()
            .unwrap();
        assert!(success, "synthetic terminal child failed");
        assert!(text.contains("TTY_FIXTURE_OK"));
        assert!(text.contains("sk-ant-oat01-fixture_abcdefghijklmnopqrstuvwxyz123456"));
    }
}
