//! create a VM, load a guest, run it and see its exits.
mod common;

use common::*;
use crunchvmm::{Error, Exit, Vm};

#[test]
fn kvm_opens_and_api_version_is_12() {
    // Vm::new checks the API version itself and fails if it is not 12.
    assert!(Vm::new(MEM_SIZE).is_ok());
}

#[test]
fn bad_memory_size_is_rejected() {
    assert!(matches!(Vm::new(0), Err(Error::BadMemorySize(0))));
    assert!(matches!(Vm::new(4097), Err(Error::BadMemorySize(4097))));
}

#[test]
fn memory_write_read_round_trips() {
    let mut vm = Vm::new(MEM_SIZE).unwrap();
    vm.write_memory(0x3000, &[1, 2, 3]).unwrap();
    let mut buf = [0u8; 3];
    vm.read_memory(0x3000, &mut buf).unwrap();
    assert_eq!(buf, [1, 2, 3]);
}

#[test]
fn memory_out_of_bounds_is_error() {
    let mut vm = Vm::new(MEM_SIZE).unwrap();
    let end = MEM_SIZE as u64;
    assert!(matches!(
        vm.write_memory(end - 1, &[0, 0]),
        Err(Error::OutOfBounds { .. })
    ));
    assert!(matches!(
        vm.read_memory(end, &mut [0u8; 1]),
        Err(Error::OutOfBounds { .. })
    ));
    // guest_addr + len overflows u64: must be OutOfBounds, not a wrap-around that passes the check.
    assert!(matches!(
        vm.write_memory(u64::MAX, &[0]),
        Err(Error::OutOfBounds { .. })
    ));
}

#[test]
fn real_mode_entry_sets_rip() {
    let mut vm = Vm::new(MEM_SIZE).unwrap();
    vm.set_real_mode_entry(0x1000).unwrap();
    assert_eq!(vm.regs().unwrap().rip, 0x1000);
    assert_eq!(vm.sregs().unwrap().cs.base, 0);
}

#[test]
fn hello_prints_4_and_halts() {
    let mut vm = vm_with(HELLO);
    set_rax_rbx(&mut vm, 2, 2);
    let exits = run_to_stop(&mut vm);
    assert_eq!(
        exits,
        [
            Exit::IoOut {
                port: 0x3f8,
                data: b"4".to_vec()
            },
            Exit::IoOut {
                port: 0x3f8,
                data: b"\n".to_vec()
            },
            Exit::Hlt,
        ]
    );
}

#[test]
fn hello_uses_registers() {
    let mut vm = vm_with(HELLO);
    set_rax_rbx(&mut vm, 3, 4);
    let exits = run_to_stop(&mut vm);
    assert_eq!(
        exits[0],
        Exit::IoOut {
            port: 0x3f8,
            data: b"7".to_vec()
        }
    );
}

#[test]
fn unmapped_write_is_mmio_exit() {
    let mut vm = vm_with(MMIO_WRITE);
    let exits = run_to_stop(&mut vm);
    assert_eq!(
        exits,
        [
            Exit::MmioWrite {
                addr: 0x8000,
                data: vec![1]
            },
            Exit::Hlt
        ]
    );
}

#[test]
fn rip_after_hlt_is_past_hlt() {
    let mut vm = vm_with(HELLO);
    set_rax_rbx(&mut vm, 2, 2);
    run_to_stop(&mut vm);
    assert_eq!(vm.regs().unwrap().rip, ENTRY + HELLO.len() as u64);
}

#[test]
fn budget_interrupts_a_spinning_guest_and_allows_resume() {
    use std::time::Duration;

    let mut vm = vm_with(&[0xeb, 0xfe, 0xf4]); // jmp $; hlt
    let budget = Duration::from_millis(10);
    vm.set_budget(Some(budget)).unwrap();
    assert_eq!(vm.run().unwrap(), Exit::BudgetExpired);
    let mut regs = vm.regs().unwrap();
    assert_eq!(regs.rip, ENTRY);
    regs.rip += 2;
    vm.set_regs(&regs).unwrap();
    std::thread::sleep(budget);
    assert_eq!(vm.run().unwrap(), Exit::Hlt);
}

#[test]
fn budget_spans_exits_and_can_be_replaced_or_cancelled() {
    use std::time::Duration;

    let mut vm = vm_with(HELLO);
    assert!(matches!(
        vm.set_budget(Some(Duration::ZERO)),
        Err(Error::ZeroBudget)
    ));
    let budget = Duration::from_millis(50);
    vm.set_budget(Some(budget)).unwrap();
    assert!(matches!(vm.run().unwrap(), Exit::IoOut { .. }));
    std::thread::sleep(budget);
    assert_eq!(vm.run().unwrap(), Exit::BudgetExpired);

    vm.set_budget(Some(Duration::from_nanos(1))).unwrap();
    vm.set_budget(Some(Duration::from_secs(5))).unwrap();
    assert!(matches!(vm.run().unwrap(), Exit::IoOut { .. }));
    vm.set_budget(Some(budget)).unwrap();
    vm.set_budget(None).unwrap();
    std::thread::sleep(budget);
    assert_eq!(vm.run().unwrap(), Exit::Hlt);
}
