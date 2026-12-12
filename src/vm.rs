use crate::{Exit, Result, kvm_regs, kvm_sregs, memory::GuestMemory};
use kvm_ioctls::{Kvm, VcpuFd, VmFd};

/// A VM with one vCPU and `memory_size` bytes of RAM at guest physical address 0.
pub struct Vm {
    // Rust drops fields in the order they are declared. The vCPU and VM fds must be closed
    // before the memory they point at is unmapped, so `memory` stays LAST.
    vcpu: VcpuFd,
    vm: VmFd,
    _kvm: Kvm,
    memory: GuestMemory,
}

impl Vm {
    /// Open /dev/kvm, check the API version is 12, create the VM, mmap `memory_size` bytes,
    /// register them as memory slot 0 at guest physical 0, create vCPU 0.
    pub fn new(memory_size: usize) -> Result<Vm> {
        let guest_mem = GuestMemory::new(memory_size)?;
        let kvm = Kvm::new()?;
        assert_eq!(kvm.get_api_version(), 12);

        let vm = kvm.create_vm()?;
        let region = kvm_userspace_memory_region {
            slot: 0,
            flags: 0,
            guest_phys_addr: 0,
            memory_size: memory_size as u64,
            userspace_addr: guest_mem.host_addr(),
        };
        // SAFETY: 
        unsafe { vm.set_user_memory_region(region)? };
        // Check that the VM mmap size is the same reported by `KVM_GET_VCPU_MMAP_SIZE`.

        /*
        
        handle to /dev/kvm = Kvm::new()
        if kvm.get_api_version() != 12 {
        Err(ApiVersion)
        }
        kvm.create_vm()
        GuestMemory::new(memory_size)
        unsafe build kvm_userspace_memory_region({ slot: 0, flags: 0, guest_phys_addr: 0, memory_size, userspace_addr: memory.host_addr() })
        unsafe {vm.set_user_memory_region(region)}
        vm.create_vcpu(0)
        build the Vm
        */
    }

    /// Size of guest memory in bytes.
    pub fn memory_size(&self) -> usize {
        todo!()
    }

    /// Copy `bytes` into guest memory at `guest_addr`. OutOfBounds if it does not fit.
    pub fn write_memory(&mut self, guest_addr: u64, bytes: &[u8]) -> Result<()> {
        todo!()
    }

    /// Copy guest memory at `guest_addr` into `buf`. OutOfBounds if it does not fit.
    pub fn read_memory(&self, guest_addr: u64, buf: &mut [u8]) -> Result<()> {
        todo!()
    }

    /// Put the vCPU in 16-bit real mode at `entry`: CS selector 0 and base 0, RIP = entry,
    /// RFLAGS = 0x2 (bit 1 is reserved and must be set). Other registers keep their values.
    pub fn set_real_mode_entry(&mut self, entry: u64) -> Result<()> {
        todo!()
    }

    /// General registers (rax..r15, rip, rflags).
    pub fn regs(&self) -> Result<kvm_regs> {
        todo!()
    }
    pub fn set_regs(&mut self, regs: &kvm_regs) -> Result<()> {
        todo!()
    }

    /// Segment and control registers (cs, ds, ..., cr0, cr3, cr4, efer).
    pub fn sregs(&self) -> Result<kvm_sregs> {
        todo!()
    }
    pub fn set_sregs(&mut self, sregs: &kvm_sregs) -> Result<()> {
        todo!()
    }

    /// Run the guest until its next exit and report it. The caller loops.
    pub fn run(&mut self) -> Result<Exit> {
        todo!()
    }
}
