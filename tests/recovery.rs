//! Stopping between the userspace and kernel halves of an I/O instruction.
mod common;

use common::*;
use crunchvmm::{Error, Exit};
use std::time::Duration;

fn accesses() -> [(Vec<u8>, Exit); 4] {
    [
        (
            vec![0xe6, 0x10],
            Exit::IoOut {
                port: 0x10,
                data: vec![0x55],
            },
        ),
        (
            vec![0xe4, 0x10],
            Exit::IoIn {
                port: 0x10,
                size: 1,
            },
        ),
        (
            vec![0xa2, 0, 0x80],
            Exit::MmioWrite {
                addr: 0x8000,
                data: vec![0x55],
            },
        ),
        (
            vec![0xa0, 0, 0x80],
            Exit::MmioRead {
                addr: 0x8000,
                size: 1,
            },
        ),
    ]
}

#[test]
fn restore_can_abandon_io_but_snapshot_cannot_capture_it() {
    for (instruction, exit) in accesses() {
        let mut vm = vm_with(&[0xf4]);
        set_rax_rbx(&mut vm, 0xaa, 0);
        let root = vm.snapshot().unwrap();
        vm.write_memory(ENTRY, &instruction).unwrap();
        set_rax_rbx(&mut vm, 0x55, 0);
        assert_eq!(vm.run().unwrap(), exit);
        assert!(matches!(vm.snapshot(), Err(Error::PendingIo)));
        assert!(matches!(
            vm.set_real_mode_entry(ENTRY),
            Err(Error::PendingIo)
        ));
        vm.restore(&root).unwrap();
        assert_eq!(vm.run().unwrap(), Exit::Hlt);
        assert_eq!(vm.regs().unwrap().rax, 0xaa);
        assert_eq!(vm.regs().unwrap().rip, ENTRY + 1);
    }
}

#[test]
fn expired_budget_completes_only_the_pending_instruction() {
    for (mut code, exit) in accesses() {
        let next = ENTRY + code.len() as u64;
        code.extend([0x43, 0xf4]); // inc bx; hlt
        let mut vm = vm_with(&code);
        set_rax_rbx(&mut vm, 0x55, 0);
        assert_eq!(vm.run().unwrap(), exit);
        vm.set_budget(Some(Duration::from_nanos(1))).unwrap();
        std::thread::sleep(Duration::from_millis(2));
        assert_eq!(vm.run().unwrap(), Exit::BudgetExpired);
        let regs = vm.regs().unwrap();
        assert_eq!(regs.rip, next);
        assert_eq!(regs.rbx, 0);
        if matches!(exit, Exit::IoIn { .. } | Exit::MmioRead { .. }) {
            assert_eq!(regs.rax, 0);
        }
        let stopped = vm.snapshot().unwrap();
        vm.restore(&stopped).unwrap();
        assert_eq!(vm.run().unwrap(), Exit::Hlt);
        assert_eq!(vm.regs().unwrap().rbx, 1);
    }
}

#[test]
fn split_mmio_completes_both_pages_before_resuming() {
    // mov ax, [0x8fff] or mov [0x8fff], ax across two unbacked pages.
    for opcode in [0xa1, 0xa3] {
        let mut vm = vm_with(&[opcode, 0xff, 0x8f, 0x43, 0xf4]); // inc bx; hlt
        set_rax_rbx(&mut vm, 0x1234, 0);
        let root = vm.snapshot().unwrap();
        let first = vm.run().unwrap();
        let second = vm.run().unwrap();
        match opcode {
            0xa1 => {
                assert_eq!(
                    first,
                    Exit::MmioRead {
                        addr: 0x8fff,
                        size: 1
                    }
                );
                assert_eq!(
                    second,
                    Exit::MmioRead {
                        addr: 0x9000,
                        size: 1
                    }
                );
            }
            _ => {
                assert_eq!(
                    first,
                    Exit::MmioWrite {
                        addr: 0x8fff,
                        data: vec![0x34]
                    }
                );
                assert_eq!(
                    second,
                    Exit::MmioWrite {
                        addr: 0x9000,
                        data: vec![0x12]
                    }
                );
            }
        }
        vm.restore(&root).unwrap();
        assert_eq!(vm.run().unwrap(), first);
        vm.restore(&root).unwrap(); // must drain the second fragment
        assert_eq!(vm.run().unwrap(), first);
        vm.set_budget(Some(Duration::from_nanos(1))).unwrap();
        std::thread::sleep(Duration::from_millis(1));
        assert_eq!(vm.run().unwrap(), Exit::BudgetExpired);
        let regs = vm.regs().unwrap();
        assert_eq!(regs.rip, ENTRY + 3);
        assert_eq!(regs.rbx, 0);
        assert_eq!(regs.rax, if opcode == 0xa1 { 0 } else { 0x1234 });
        assert_eq!(vm.run().unwrap(), Exit::Hlt);
        assert_eq!(vm.regs().unwrap().rbx, 1);
    }
}
