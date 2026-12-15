use crate::{Error, Result, Vm, kvm_regs, kvm_sregs};

/// Independent copy of RAM, general and special registers, and KVM FPU state.
/// Does not include pending vCPU events or the full XSAVE state.
#[derive(Clone)]
pub struct Snapshot {
    memory: Vec<u8>,
    regs: kvm_regs,
    sregs: kvm_sregs,
    fpu: kvm_bindings::kvm_fpu,
}

impl Vm {
    /// Copy RAM and supported CPU state at a coherent stop.
    pub fn snapshot(&self) -> Result<Snapshot> {
        let mut memory = vec![0u8; self.memory_size()];
        self.read_memory(0, &mut memory)?;

        let regs = self.regs()?;

        let sregs = self.sregs()?;

        Ok(Snapshot {
            memory,
            regs,
            sregs,
            fpu: self.vcpu.get_fpu()?,
        })
    }

    /// Restore captured state. Return [`Error::SnapshotMismatch`] if RAM sizes differ.
    pub fn restore(&mut self, snapshot: &Snapshot) -> Result<()> {
        if snapshot.memory.len() != self.memory_size() {
            return Err(Error::SnapshotMismatch);
        }
        self.write_memory(0, &snapshot.memory)?;
        self.set_sregs(&snapshot.sregs)?;
        self.vcpu.set_fpu(&snapshot.fpu)?;
        self.set_regs(&snapshot.regs)?;
        Ok(())
    }
}
