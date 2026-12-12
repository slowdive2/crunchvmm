use crate::{Result, Vm, kvm_regs, kvm_sregs};

/// fully qualified snapshot: every byte of memory plus the vCPU registers
/// independent of the Vm: changing the VM afterwards never changes a Snapshot
#[derive(Clone)]
pub struct Snapshot {
    memory: Vec<u8>,
    regs: kvm_regs,
    sregs: kvm_sregs,
}

impl Vm {
    /// Copy memory, regs and sregs.
    pub fn snapshot(&self) -> Result<Snapshot> {
        todo!()
    }

    /// Put memory, sregs and regs back exactly as they were. SnapshotMismatch if the sizes differ.
    pub fn restore(&mut self, snapshot: &Snapshot) -> Result<()> {
        todo!()
    }
}
