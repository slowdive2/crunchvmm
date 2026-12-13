use crate::{Error, Result, Vm, kvm_regs, kvm_sregs};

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
        let mut memory = vec![0u8; self.memory_size()];
        self.read_memory(0, &mut memory)?;

        let regs = self.regs()?;

        let sregs = self.sregs()?;

        Ok(Snapshot {
            memory,
            regs,
            sregs,
        })
    }

    /// Put memory, sregs and regs back exactly as they were. SnapshotMismatch if the sizes differ.
    pub fn restore(&mut self, snapshot: &Snapshot) -> Result<()> {
        if snapshot.memory.len() != self.memory_size() {
            return Err(Error::SnapshotMismatch);
        }
        self.write_memory(0, &snapshot.memory)?;
        self.set_sregs(&snapshot.sregs)?;
        self.set_regs(&snapshot.regs)?;
        Ok(())
    }
}
