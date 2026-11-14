use std::io;
use std::process::{Child, Command};

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtSuspendProcess(process: HANDLE) -> i32;
        fn NtResumeProcess(process: HANDLE) -> i32;
    }

    pub struct Job(HANDLE);

    // SAFETY: a job object handle may be used and closed from any thread.
    unsafe impl Send for Job {}

    impl Job {
        pub fn new() -> io::Result<Self> {
            // SAFETY: null attributes and name are valid arguments; the result is checked.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(handle);
            // SAFETY: the structure is plain data and all zero bytes is a valid value.
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: the handle is a live job object and the pointer and size describe `info`.
            let set = unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&info).cast::<c_void>(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if set == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }

        pub fn assign(&self, child: &Child) -> io::Result<()> {
            // SAFETY: both handles are live; the child handle is owned by `child`.
            let assigned = unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) };
            if assigned == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle was created by `new` and is closed exactly once.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    pub fn suspend(child: &Child) -> io::Result<()> {
        // SAFETY: the handle is owned by `child` and stays valid for the call.
        let status = unsafe { NtSuspendProcess(child.as_raw_handle()) };
        status_to_result(status)
    }

    pub fn resume(child: &Child) -> io::Result<()> {
        // SAFETY: the handle is owned by `child` and stays valid for the call.
        let status = unsafe { NtResumeProcess(child.as_raw_handle()) };
        status_to_result(status)
    }

    fn status_to_result(status: i32) -> io::Result<()> {
        if status >= 0 {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "system call failed ({status:#x})"
            )))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;
    use std::process::{Child, Command, Stdio};

    pub struct Job;

    impl Job {
        pub fn new() -> io::Result<Self> {
            Ok(Self)
        }

        pub fn assign(&self, _: &Child) -> io::Result<()> {
            Ok(())
        }
    }

    fn signal(child: &Child, name: &str) -> io::Result<()> {
        let status = Command::new("kill")
            .arg(format!("-{name}"))
            .arg(child.id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("kill failed"))
        }
    }

    pub fn suspend(child: &Child) -> io::Result<()> {
        signal(child, "STOP")
    }

    pub fn resume(child: &Child) -> io::Result<()> {
        signal(child, "CONT")
    }
}

#[cfg(target_os = "linux")]
mod tie {
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};
    use std::sync::mpsc::{Sender, channel};

    pub struct Keeper(#[allow(dead_code)] Sender<()>);

    pub fn spawn_tied(mut command: Command) -> io::Result<(Child, Keeper)> {
        let (spawned_tx, spawned_rx) = channel();
        let (hold_tx, hold_rx) = channel::<()>();
        std::thread::Builder::new()
            .name("mako-local-parent".into())
            .spawn(move || {
                let parent = std::process::id() as libc::pid_t;
                // SAFETY: the closure runs between fork and exec and only calls prctl and
                // getppid, which are async-signal-safe and allocate nothing.
                unsafe {
                    command.pre_exec(move || {
                        if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong) != 0
                        {
                            return Err(io::Error::last_os_error());
                        }
                        if libc::getppid() != parent {
                            return Err(io::Error::other("the client has already ended"));
                        }
                        Ok(())
                    });
                }
                let spawned = command.spawn();
                let started = spawned.is_ok();
                let _ = spawned_tx.send(spawned);
                if started {
                    let _ = hold_rx.recv();
                }
            })?;
        let child = spawned_rx
            .recv()
            .map_err(|_| io::Error::other("cannot start the process"))??;
        Ok((child, Keeper(hold_tx)))
    }
}

#[cfg(not(target_os = "linux"))]
mod tie {
    use std::io;
    use std::process::{Child, Command};

    pub struct Keeper;

    pub fn spawn_tied(mut command: Command) -> io::Result<(Child, Keeper)> {
        Ok((command.spawn()?, Keeper))
    }
}

pub use imp::Job;
pub use tie::Keeper;

pub fn spawn_tied(command: Command) -> io::Result<(Child, Keeper)> {
    tie::spawn_tied(command)
}

pub fn suspend(child: &Child) -> io::Result<()> {
    imp::suspend(child)
}

pub fn resume(child: &Child) -> io::Result<()> {
    imp::resume(child)
}
