/// Why Vm::run returned. Owned data: it does not borrow the vCPU, so the caller can keep
/// it while calling run() again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exit {
    /// The guest ran HLT. With no in-kernel interrupt controller this always comes back to us.
    Hlt,
    /// OUT instruction: the guest wrote `data` to I/O `port`.
    IoOut { port: u16, data: Vec<u8> },
    /// IN instruction. Not supported yet: the guest reads whatever was in KVM's buffer.
    IoIn { port: u16, size: usize },
    /// The guest read a guest physical address that has no memory behind it. Not supported yet.
    MmioRead { addr: u64, size: usize },
    /// The guest wrote `data` to a guest physical address that has no memory behind it.
    MmioWrite { addr: u64, data: Vec<u8> },
    /// Triple fault, or the guest asked for a shutdown. The guest cannot continue.
    Shutdown,
    /// The CPU refused to enter the guest. `reason` is the hardware failure reason.
    FailEntry { reason: u64 },
    /// KVM could not handle something itself (often an instruction it could not emulate).
    InternalError,
    /// Any other KVM exit, kept as its Debug text so nothing is ever silently dropped.
    Other(String),
}
