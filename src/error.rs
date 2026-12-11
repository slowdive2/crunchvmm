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
    OutOfBounds { guest_addr: u64, len: usize },
    /// restore() was given a snapshot taken from a VM with a different memory size.
    SnapshotMismatch,
}

/// `Result` with this crate's Error.
pub type Result<T> = std::result::Result<T, Error>;

impl From<kvm_ioctls::Error> for Error { fn from(e: kvm_ioctls::Error) -> Self { todo!() } }
impl std::fmt::Display for Error { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { todo!() } }
impl std::error::Error for Error {}