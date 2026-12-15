use crate::vm::ExecutionState;
use crate::{Error, Result, Vm, kvm_regs, kvm_sregs};

/// Independent copy of RAM, general and special registers, and KVM FPU state.
/// Includes KVM vCPU events, but excludes full XSAVE and device state.
#[derive(Clone)]
pub struct Snapshot {
    memory: Vec<u8>,
    regs: kvm_regs,
    sregs: kvm_sregs,
    fpu: kvm_bindings::kvm_fpu,
    events: kvm_bindings::kvm_vcpu_events,
}

impl Vm {
    /// Copy RAM and supported CPU state at a coherent stop.
    pub fn snapshot(&self) -> Result<Snapshot> {
        self.require_ready()?;
        let mut memory = vec![0u8; self.memory_size()];
        self.read_memory(0, &mut memory)?;

        let regs = self.regs()?;

        let sregs = self.sregs()?;

        Ok(Snapshot {
            memory,
            regs,
            sregs,
            fpu: self.vcpu.get_fpu()?,
            events: self.vcpu.get_vcpu_events()?,
        })
    }

    /// Restore captured state. Return [`Error::SnapshotMismatch`] if RAM sizes differ.
    /// Finish pending I/O before replacing RAM. A failed CPU restore retires
    /// this VM. Host deadlines remain under the caller's control.
    pub fn restore(&mut self, snapshot: &Snapshot) -> Result<()> {
        if snapshot.memory.len() != self.memory_size() {
            return Err(Error::SnapshotMismatch);
        }
        self.finish_io()?;
        // No partial restore can be resumed. Install events last because
        // setting general registers can clear a pending exception.
        self.state = ExecutionState::Retired;
        self.write_memory(0, &snapshot.memory)?;
        self.vcpu.set_sregs(&snapshot.sregs)?;
        self.vcpu.set_fpu(&snapshot.fpu)?;
        self.vcpu.set_regs(&snapshot.regs)?;
        self.vcpu.set_vcpu_events(&snapshot.events)?;
        self.state = ExecutionState::Ready;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_replaces_interrupt_shadow_when_supported() {
        let mut vm = Vm::new(4096).unwrap();
        let clean = vm.snapshot().unwrap();
        let mut events = clean.events;
        if events.flags & kvm_bindings::KVM_VCPUEVENT_VALID_SHADOW == 0 {
            return;
        }
        events.interrupt.shadow = kvm_bindings::KVM_X86_SHADOW_INT_STI as u8;
        vm.vcpu.set_vcpu_events(&events).unwrap();
        let blocked = vm.snapshot().unwrap();
        assert_ne!(blocked.events.interrupt.shadow, 0);
        vm.restore(&clean).unwrap();
        assert_eq!(vm.vcpu.get_vcpu_events().unwrap().interrupt.shadow, 0);
        vm.restore(&blocked).unwrap();
        assert_eq!(
            vm.vcpu.get_vcpu_events().unwrap().interrupt.shadow,
            blocked.events.interrupt.shadow
        );
    }
}
