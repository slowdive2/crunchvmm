use crate::{Error, Exit, Result, kvm_regs, kvm_sregs, memory::GuestMemory};
use kvm_bindings::kvm_userspace_memory_region;
use kvm_ioctls::{Cap, Kvm, VcpuExit, VcpuFd, VmFd};
use std::time::{Duration, Instant};

// Recovery has its own allowance because the execution budget may have expired.
// Neither limit can preempt a single blocked ioctl.
const IO_RECOVERY_BUDGET: Duration = Duration::from_millis(5);
const IO_RECOVERY_ATTEMPTS: usize = 16;

// Host bookkeeping only. Snapshots can only be created at Ready.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExecutionState {
    Ready,
    PendingIo,
    Retired,
}

/// A VM with one vCPU and `memory_size` bytes of RAM at guest physical address 0.
pub struct Vm {
    // Rust drops fields in the order they are declared. The vCPU and VM fds must be closed
    // before the memory they point at is unmapped, so `memory` stays LAST.
    pub(crate) vcpu: VcpuFd,
    _vm: VmFd,
    _kvm: Kvm,
    immediate_exit_supported: bool,
    pub(crate) state: ExecutionState,
    timer: Option<crate::timer::Timer>,
    memory: GuestMemory,
}

impl Vm {
    /// Open /dev/kvm, check the API version is 12, create the VM, mmap `memory_size` bytes,
    /// register them as memory slot 0 at guest physical 0, create vCPU 0.
    pub fn new(memory_size: usize) -> Result<Vm> {
        let guest_mem = GuestMemory::new(memory_size)?;
        let kvm = Kvm::new()?;
        let v = kvm.get_api_version();
        if v != 12 {
            return Err(Error::ApiVersion(v));
        }

        let vm = kvm.create_vm()?;
        let region = kvm_userspace_memory_region {
            slot: 0,
            flags: 0,
            guest_phys_addr: 0,
            memory_size: memory_size as u64,
            userspace_addr: guest_mem.host_addr(),
        };
        // SAFETY: userspace_addr thru userspace_addr+len is already mapped as r/w, stays mapped (memory is the last field of Vm, so its unmapped only after Vm's fd is closed)until Drop(), which covers the Vm lifetime
        unsafe { vm.set_user_memory_region(region)? };
        let vcpu = vm.create_vcpu(0)?;
        Ok(Vm {
            vcpu,
            _vm: vm,
            immediate_exit_supported: kvm.check_extension(Cap::ImmediateExit),
            _kvm: kvm,
            state: ExecutionState::Ready,
            timer: None,
            memory: guest_mem,
        })
    }

    /// Size of guest memory in bytes.
    pub fn memory_size(&self) -> usize {
        self.memory.len()
    }

    /// guest_addr = offset b/c slot 0 starts at 0
    /// Copy `bytes` into guest memory at `guest_addr`. OutOfBounds if it does not fit.
    pub fn write_memory(&mut self, guest_addr: u64, bytes: &[u8]) -> Result<()> {
        let end = match guest_addr.checked_add(bytes.len() as u64) {
            Some(end) if end <= self.memory.len() as u64 => end,
            _ => {
                return Err(Error::OutOfBounds {
                    guest_addr,
                    len: bytes.len(),
                });
            }
        };
        self.memory.as_mut_slice()[guest_addr as usize..end as usize].copy_from_slice(bytes);
        Ok(())
    }

    /// guest_addr = offset b/c slot 0 starts at 0
    /// Copy guest memory at `guest_addr` into `buf`. OutOfBounds if it does not fit.
    pub fn read_memory(&self, guest_addr: u64, buf: &mut [u8]) -> Result<()> {
        let end = match guest_addr.checked_add(buf.len() as u64) {
            Some(end) if end <= self.memory.len() as u64 => end,
            _ => {
                return Err(Error::OutOfBounds {
                    guest_addr,
                    len: buf.len(),
                });
            }
        };

        buf.copy_from_slice(&self.memory.as_slice()[guest_addr as usize..end as usize]);

        Ok(())
    }

    /// Put the vCPU in 16-bit real mode at `entry`: CS selector 0 and base 0, RIP = entry,
    /// RFLAGS = 0x2 (bit 1 is reserved and must be set). Other registers keep their values.
    pub fn set_real_mode_entry(&mut self, entry: u64) -> Result<()> {
        self.require_ready()?;
        let mut sregs = self.vcpu.get_sregs()?;
        sregs.cs.base = 0;
        sregs.cs.selector = 0;
        self.vcpu.set_sregs(&sregs)?;

        let mut regs = self.vcpu.get_regs()?;
        regs.rip = entry;
        regs.rflags = 0x2;
        self.vcpu.set_regs(&regs)?;
        Ok(())
    }

    /// General registers (rax..r15, rip, rflags).
    pub fn regs(&self) -> Result<kvm_regs> {
        Ok(self.vcpu.get_regs()?)
    }
    /// Set vm regs
    pub fn set_regs(&mut self, regs: &kvm_regs) -> Result<()> {
        self.require_ready()?;
        Ok(self.vcpu.set_regs(regs)?)
    }

    /// Segment and control registers (cs, ds, ..., cr0, cr3, cr4, efer).
    pub fn sregs(&self) -> Result<kvm_sregs> {
        Ok(self.vcpu.get_sregs()?)
    }
    /// Set vm sregs
    pub fn set_sregs(&mut self, sregs: &kvm_sregs) -> Result<()> {
        self.require_ready()?;
        Ok(self.vcpu.set_sregs(sregs)?)
    }

    pub(crate) fn require_ready(&self) -> Result<()> {
        match self.state {
            ExecutionState::Ready => Ok(()),
            ExecutionState::PendingIo => Err(Error::PendingIo),
            ExecutionState::Retired => Err(Error::Retired),
        }
    }

    // KVM finishes port and MMIO instructions on the next KVM_RUN. At a
    // restore or deadline we must not execute the following instruction.
    pub(crate) fn finish_io(&mut self) -> Result<()> {
        if self.state != ExecutionState::PendingIo {
            return self.require_ready();
        }
        self.complete_pending_io(IO_RECOVERY_BUDGET, IO_RECOVERY_ATTEMPTS)
    }

    fn complete_pending_io(&mut self, budget: Duration, attempts: usize) -> Result<()> {
        self.state = ExecutionState::Retired;
        if !self.immediate_exit_supported {
            return Err(Error::Retired);
        }
        let deadline = Instant::now() + budget;
        self.vcpu.set_kvm_immediate_exit(1);
        let result = Self::drain_io(&mut self.vcpu, deadline, attempts);
        self.vcpu.set_kvm_immediate_exit(0);
        result?;
        self.state = ExecutionState::Ready;
        Ok(())
    }

    fn drain_io(vcpu: &mut VcpuFd, deadline: Instant, attempts: usize) -> Result<()> {
        for _ in 0..attempts {
            if Instant::now() >= deadline {
                break;
            }
            match vcpu.run() {
                // KVM reports EINTR after finishing the instruction with
                // immediate_exit asserted. A split access may exit again first.
                Err(e) if e.errno() == libc::EINTR => return Ok(()),
                Err(e) => return Err(e.into()),
                // Device-free guests use the same zero response as Exit::from.
                // Discard abandoned writes without allocating an owned Exit.
                Ok(VcpuExit::IoIn(_, data) | VcpuExit::MmioRead(_, data)) => data.fill(0),
                Ok(VcpuExit::IoOut(..) | VcpuExit::MmioWrite(..)) => {}
                Ok(_) => return Err(Error::Retired),
            }
        }
        Err(Error::Retired)
    }

    /// Run to the next exit. Re-entry completes pending I/O. Unsupported
    /// stops retire this VM after reporting the original exit.
    pub fn run(&mut self) -> Result<Exit> {
        if self.state == ExecutionState::Retired {
            return Err(Error::Retired);
        }
        loop {
            if let Some(timer) = &mut self.timer
                && timer.take_expiration()?
            {
                self.finish_io()?;
                return Ok(Exit::BudgetExpired);
            }
            match self.vcpu.run() {
                Ok(exit) => {
                    let exit = Exit::from(exit);
                    self.state = match exit {
                        Exit::Hlt => ExecutionState::Ready,
                        Exit::IoOut { .. }
                        | Exit::IoIn { .. }
                        | Exit::MmioRead { .. }
                        | Exit::MmioWrite { .. } => ExecutionState::PendingIo,
                        _ => ExecutionState::Retired,
                    };
                    return Ok(exit);
                }
                // KVM completes pending I/O before checking signals. Recheck
                // our deadline even if an unrelated signal woke the vCPU.
                Err(e) if e.errno() == libc::EINTR => self.state = ExecutionState::Ready,
                Err(e) => {
                    self.state = ExecutionState::Retired;
                    return Err(e.into());
                }
            }
        }
    }

    /// Start or replace a monotonic wall-clock budget, or cancel it with `None`.
    /// Time between calls to [`Vm::run`] counts. Expiry is reported once and
    /// disarms the timer. A zero duration returns [`Error::ZeroBudget`].
    ///
    /// Budgeted execution reserves SIGRTMIN process-wide. Keep it unblocked
    /// on the VM thread while running the guest.
    pub fn set_budget(&mut self, budget: Option<std::time::Duration>) -> Result<()> {
        if let Some(duration) = budget {
            if duration.is_zero() {
                return Err(Error::ZeroBudget);
            }
            if self.timer.is_none() {
                self.timer = Some(crate::timer::Timer::new()?);
            }
        }
        if let Some(timer) = &mut self.timer {
            timer.set(budget)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhausted_recovery_limits_clear_immediate_exit_and_retire() {
        for (budget, attempts) in [(Duration::ZERO, 16), (Duration::from_secs(1), 1)] {
            let mut vm = Vm::new(4096).unwrap();
            // A split MMIO read needs another exit before completion.
            vm.write_memory(0, &[0xa1, 0xff, 0x8f, 0xf4]).unwrap();
            vm.set_real_mode_entry(0).unwrap();
            assert!(matches!(vm.run().unwrap(), Exit::MmioRead { size: 1, .. }));
            assert!(matches!(
                vm.complete_pending_io(budget, attempts),
                Err(Error::Retired)
            ));
            assert_eq!(vm.vcpu.get_kvm_run().immediate_exit, 0);
            assert!(matches!(vm.run(), Err(Error::Retired)));
        }
    }

    #[test]
    fn unresolved_io_retires_worker_without_running_more_code() {
        let mut vm = Vm::new(4096).unwrap();
        vm.write_memory(0, &[0xe6, 0x10, 0xf4]).unwrap(); // out 0x10, al; hlt
        vm.set_real_mode_entry(0).unwrap();
        let root = vm.snapshot().unwrap();
        assert!(matches!(vm.run().unwrap(), Exit::IoOut { .. }));
        vm.immediate_exit_supported = false;
        assert!(matches!(vm.restore(&root), Err(Error::Retired)));
        assert!(matches!(vm.snapshot(), Err(Error::Retired)));
        assert!(matches!(vm.run(), Err(Error::Retired)));
        assert!(matches!(vm.restore(&root), Err(Error::Retired)));
    }
}
