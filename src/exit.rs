use kvm_ioctls::VcpuExit;
/// Why Vm::run returned. Owned data: it does not borrow the vCPU, so the caller can keep
/// it while calling run() again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exit {
    /// The guest ran HLT. With no in-kernel interrupt controller this always comes back to us.
    Hlt,
    /// OUT instruction: the guest wrote `data` to I/O `port`.
    IoOut {
        /// i/o port written to
        port: u16,
        /// bytes written (1, 2 or 4)
        data: Vec<u8>,
    },
    /// IN instruction. Unimplemented ports return zero.
    IoIn {
        /// i/o port read from
        port: u16,
        /// bytes requested (1, 2 or 4)
        size: usize,
    },
    /// The guest read an unbacked address. Unimplemented devices return zero.
    MmioRead {
        /// guest physical address read from
        addr: u64,
        /// bytes requested
        size: usize,
    },
    /// The guest wrote `data` to a guest physical address that has no memory behind it.
    MmioWrite {
        /// guest physical address written to
        addr: u64,
        /// bytes written
        data: Vec<u8>,
    },
    /// Triple fault, or the guest asked for a shutdown. The guest cannot continue.
    Shutdown,
    /// The CPU refused to enter the guest. `reason` is the hardware failure reason.
    FailEntry {
        /// hardware entry failure reason (on amd/svm usually all ones)
        reason: u64,
    },
    /// KVM could not handle something itself (often an instruction it could not emulate).
    InternalError,
    /// The wall-clock budget set with [`crate::Vm::set_budget`] expired.
    /// The timer is disarmed and the caller can restore or resume the guest.
    BudgetExpired,
    /// Any other KVM exit, kept as its Debug text so nothing is ever silently dropped.
    Other(String),
}

impl From<VcpuExit<'_>> for Exit {
    fn from(exit: VcpuExit<'_>) -> Self {
        match exit {
            // performance: change the to_vec() calls later
            VcpuExit::Hlt => Exit::Hlt,
            VcpuExit::IoOut(port, data) => Exit::IoOut {
                port,
                data: data.to_vec(),
            },
            VcpuExit::IoIn(port, data) => {
                data.fill(0);
                Exit::IoIn {
                    port,
                    size: data.len(),
                }
            }
            VcpuExit::MmioRead(addr, data) => {
                data.fill(0);
                Exit::MmioRead {
                    addr,
                    size: data.len(),
                }
            }
            VcpuExit::MmioWrite(addr, data) => Exit::MmioWrite {
                addr,
                data: data.to_vec(),
            },
            VcpuExit::Shutdown => Exit::Shutdown,
            VcpuExit::FailEntry(reason, _cpu) => Exit::FailEntry { reason },
            VcpuExit::InternalError => Exit::InternalError,
            other => Exit::Other(format!("{other:?}")),
        }
    }
}
