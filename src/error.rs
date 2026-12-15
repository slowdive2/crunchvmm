/// Everything that can go wrong on the host side. Guest behaviour is never an Error:
/// it is an Exit (see exit.rs).
#[derive(Debug)]
pub enum Error {
    /// A KVM ioctl failed: opening /dev/kvm, creating the VM or vCPU, KVM_RUN, get/set registers.
    Kvm(kvm_ioctls::Error),
    /// KVM_GET_API_VERSION returned something other than 12.
    ApiVersion(i32),
    /// mmap of guest memory failed.
    Mmap(std::io::Error),
    /// Memory size was 0 or not a multiple of 4096.
    BadMemorySize(usize),
    /// A host access to guest memory fell outside it.
    OutOfBounds {
        /// guest physical address the access started at
        guest_addr: u64,
        /// length of the access in bytes
        len: usize,
    },
    /// restore() was given a snapshot taken from a VM with a different memory size.
    SnapshotMismatch,
    /// A port or MMIO operation must finish before CPU state can be changed or saved.
    PendingIo,
    /// Execution or recovery left this worker unusable. Create a fresh VM.
    Retired,
    /// A zero duration cannot arm a POSIX timer.
    ZeroBudget,
    /// Failed to configure the guest execution timer or its signal.
    Timer(std::io::Error),
}

/// `Result` with this crate's Error.
pub type Result<T> = std::result::Result<T, Error>;

impl From<kvm_ioctls::Error> for Error {
    fn from(e: kvm_ioctls::Error) -> Self {
        Error::Kvm(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::PendingIo => write!(f, "pending guest I/O requires KVM re-entry"),
            Error::Retired => write!(f, "VM cannot be reused, create a fresh VM"),
            Error::ZeroBudget => write!(f, "guest budget must be positive"),
            Error::Timer(e) => write!(f, "guest timer failed: {e}"),
            Error::Kvm(e) => write!(f, "KVM ioctl failed: {}", e),
            Error::ApiVersion(v) => write!(f, "KVM API version must be 12, current version: {}", v),
            Error::Mmap(m) => write!(f, "mmap of guest memory failed: {}", m),
            Error::BadMemorySize(s) => write!(
                f,
                "memory size was 0 or not a multiple of 4096. Memory size provided: {}",
                s
            ),
            Error::OutOfBounds { guest_addr, len } => write!(
                f,
                "access to guest memory outside of bounds. guest_addr: {}, len: {}",
                guest_addr, len
            ),
            Error::SnapshotMismatch => write!(
                f,
                "restore() was given a snapshot taken from a VM with a different memory size"
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Kvm(e) => Some(e),
            Error::Mmap(e) | Error::Timer(e) => Some(e),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error as _;

    #[test]
    fn wrapped_error_has_source() {
        let error = Error::Mmap(std::io::Error::from_raw_os_error(12));
        let cause = error.source().expect("Mmap should expose its cause");
        let io_error = cause
            .downcast_ref::<std::io::Error>()
            .expect("Mmap should wrap an I/O error");

        assert_eq!(io_error.raw_os_error(), Some(12));
    }

    #[test]
    fn bad_memory_size_has_no_source() {
        assert!(Error::BadMemorySize(0).source().is_none());
    }
}
