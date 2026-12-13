use crate::{Error, Exit, Result, kvm_regs, kvm_sregs, memory::GuestMemory};
use kvm_bindings::kvm_userspace_memory_region;
use kvm_ioctls::{Kvm, VcpuFd, VmFd};

/// A VM with one vCPU and `memory_size` bytes of RAM at guest physical address 0.
pub struct Vm {
    // Rust drops fields in the order they are declared. The vCPU and VM fds must be closed
    // before the memory they point at is unmapped, so `memory` stays LAST.
    vcpu: VcpuFd,
    _vm: VmFd,
    _kvm: Kvm,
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
            _kvm: kvm,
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
        Ok(self.vcpu.set_regs(regs)?)
    }

    /// Segment and control registers (cs, ds, ..., cr0, cr3, cr4, efer).
    pub fn sregs(&self) -> Result<kvm_sregs> {
        Ok(self.vcpu.get_sregs()?)
    }
    /// Set vm sregs
    pub fn set_sregs(&mut self, sregs: &kvm_sregs) -> Result<()> {
        Ok(self.vcpu.set_sregs(sregs)?)
    }

    /// Run the guest until its next exit and report it. The caller loops.
    pub fn run(&mut self) -> Result<Exit> {
        Ok(self.vcpu.run()?.into())
    }
}
