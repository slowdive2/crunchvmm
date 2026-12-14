use crate::{Error, Result};
use std::io;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// The signal only wakes KVM_RUN. The per-VM deadline determines expiry.
extern "C" fn interrupt(_: libc::c_int) {}

fn install_handler(signal: libc::c_int) -> io::Result<()> {
    // SAFETY: both actions are plain C data. sigaction copies the new action.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        if libc::sigaction(signal, std::ptr::null(), &mut action) == -1 {
            return Err(io::Error::last_os_error());
        }
        if action.sa_sigaction != libc::SIG_DFL {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "SIGRTMIN is already in use",
            ));
        }
        let mut handler: libc::sigaction = std::mem::zeroed();
        handler.sa_sigaction = interrupt as *const () as usize;
        libc::sigemptyset(&mut handler.sa_mask);
        // Leave SA_RESTART clear so KVM_RUN returns EINTR.
        if libc::sigaction(signal, &handler, std::ptr::null_mut()) == -1 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

pub(crate) struct Timer {
    id: libc::timer_t,
    deadline: Option<Instant>,
}

impl Timer {
    pub(crate) fn new() -> Result<Self> {
        let signal = libc::SIGRTMIN();
        static HANDLER: OnceLock<io::Result<()>> = OnceLock::new();
        if let Err(e) = HANDLER.get_or_init(|| install_handler(signal)) {
            return Err(Error::Timer(io::Error::new(e.kind(), e.to_string())));
        }

        // SAFETY: the mask is written by pthread_sigmask before inspection.
        unsafe {
            let mut mask = std::mem::zeroed();
            let rc = libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &mut mask);
            if rc != 0 {
                return Err(Error::Timer(io::Error::from_raw_os_error(rc)));
            }
            if libc::sigismember(&mask, signal) == 1 {
                return Err(Error::Timer(io::Error::other(
                    "SIGRTMIN is blocked on the VM thread",
                )));
            }
        }

        // SAFETY: zeroed sigevent with the Linux thread notification fields
        // initialized. The timer handle keeps this type bound to this thread.
        unsafe {
            let mut event: libc::sigevent = std::mem::zeroed();
            event.sigev_notify = libc::SIGEV_THREAD_ID;
            event.sigev_signo = signal;
            event.sigev_notify_thread_id = libc::gettid();
            let mut id = std::ptr::null_mut();
            if libc::timer_create(libc::CLOCK_MONOTONIC, &mut event, &mut id) == -1 {
                return Err(Error::Timer(io::Error::last_os_error()));
            }
            Ok(Self { id, deadline: None })
        }
    }

    pub(crate) fn set(&mut self, budget: Option<Duration>) -> Result<()> {
        let duration = budget.unwrap_or_default();
        let too_large = || {
            Error::Timer(io::Error::new(
                io::ErrorKind::InvalidInput,
                "budget too large",
            ))
        };
        let spec = libc::itimerspec {
            // Repeat in case the first signal lands between the deadline
            // check and KVM_RUN. A zero it_value disarms even with an interval.
            it_interval: libc::timespec {
                tv_sec: 0,
                tv_nsec: 1_000_000,
            },
            it_value: libc::timespec {
                tv_sec: duration.as_secs().try_into().map_err(|_| too_large())?,
                tv_nsec: duration.subsec_nanos().into(),
            },
        };
        let deadline = budget
            .map(|d| Instant::now().checked_add(d).ok_or_else(too_large))
            .transpose()?;
        // SAFETY: id is live until Drop and the kernel copies spec.
        if unsafe { libc::timer_settime(self.id, 0, &spec, std::ptr::null_mut()) } == -1 {
            return Err(Error::Timer(io::Error::last_os_error()));
        }
        self.deadline = deadline;
        Ok(())
    }

    pub(crate) fn take_expiration(&mut self) -> Result<bool> {
        if self.deadline.is_some_and(|end| Instant::now() >= end) {
            self.set(None)?;
            return Ok(true);
        }
        Ok(false)
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        // SAFETY: this timer is owned exclusively by self.
        unsafe { libc::timer_delete(self.id) };
    }
}
