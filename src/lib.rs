//! minivmm: a minimal virtual machine monitor on Linux KVM.
//!
//! One VM, one vCPU, one contiguous block of guest memory at guest physical address 0.
//! The caller loads code, sets registers, calls [`Vm::run`] in a loop and decides what
//! each [`Exit`] means. [`Vm::snapshot`] and [`Vm::restore`] save and reset RAM
//! and the CPU state described by [`Snapshot`].
#![warn(missing_docs)]

#[cfg(not(target_os = "linux"))]
compile_error!("minivmm needs Linux KVM (/dev/kvm). Build it on the Linux box.");

mod error;
mod exit;
mod memory;
mod snapshot;
mod timer;
mod vm;

pub use error::{Error, Result};
pub use exit::Exit;
pub use snapshot::Snapshot;
pub use vm::Vm;

/// Register structs are KVM's own; re-exported so callers do not need kvm-bindings.
pub use kvm_bindings::{kvm_regs, kvm_segment, kvm_sregs};
