//! Milestone 2: snapshot and restore.
mod common;

use common::*;
use crunchvmm::{Error, Vm};

/// Run COUNTER from wherever the vCPU is to its Hlt, and return what it wrote to port 0x10.
fn run_counter(vm: &mut Vm) -> Vec<u8> {
    port_output(&run_to_stop(vm), 0x10)
}

fn counter_byte(vm: &Vm) -> u8 {
    let mut b = [0u8; 1];
    vm.read_memory(COUNTER_ADDR, &mut b).unwrap();
    b[0]
}

#[test]
fn without_restore_counter_keeps_counting() {
    // Control: proves state persists between runs, so the restore tests below mean something.
    let mut vm = vm_with(COUNTER);
    assert_eq!(run_counter(&mut vm), [1]);
    vm.set_real_mode_entry(ENTRY).unwrap();
    assert_eq!(run_counter(&mut vm), [2]);
}

#[test]
fn restore_undoes_memory_write() {
    let mut vm = vm_with(COUNTER);
    let snap = vm.snapshot().unwrap();
    assert_eq!(run_counter(&mut vm), [1]);
    vm.restore(&snap).unwrap();
    assert_eq!(run_counter(&mut vm), [1]);
    assert_eq!(counter_byte(&vm), 1);
}

#[test]
fn restore_resets_registers() {
    let mut vm = vm_with(COUNTER);
    let before = vm.regs().unwrap();
    let snap = vm.snapshot().unwrap();
    run_counter(&mut vm);
    assert_ne!(
        vm.regs().unwrap().rip,
        ENTRY,
        "rip should have moved past the code"
    );
    vm.restore(&snap).unwrap();
    let after = vm.regs().unwrap();
    assert_eq!(after.rip, ENTRY);
    assert_eq!(after.rax, before.rax);
}

#[test]
fn snapshot_is_independent_copy() {
    let mut vm = vm_with(COUNTER);
    let mut old = [0u8; 1];
    vm.read_memory(0x3000, &mut old).unwrap();
    let snap = vm.snapshot().unwrap();
    vm.write_memory(0x3000, &[0xAA]).unwrap();
    vm.restore(&snap).unwrap();
    let mut now = [0u8; 1];
    vm.read_memory(0x3000, &mut now).unwrap();
    assert_eq!(now, old);
}

#[test]
fn restore_many_times_is_stable() {
    let mut vm = vm_with(COUNTER);
    let snap = vm.snapshot().unwrap();
    for i in 0..1000 {
        vm.restore(&snap).unwrap();
        assert_eq!(run_counter(&mut vm), [1], "iteration {i}");
    }
}

#[test]
fn restore_rejects_other_size() {
    let small = Vm::new(MEM_SIZE).unwrap();
    let snap = small.snapshot().unwrap();
    let mut big = Vm::new(2 * MEM_SIZE).unwrap();
    assert!(matches!(big.restore(&snap), Err(Error::SnapshotMismatch)));
}
