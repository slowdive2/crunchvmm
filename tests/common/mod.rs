//! Shared helpers for the integration tests. Each test file loads this with `mod common;`.
// Not every test file uses every helper, and each file is its own crate, so silence dead-code warnings.
#![allow(dead_code)]

use crunchvmm::{Exit, Vm};

/// 16 KiB of guest memory: 0x0000 to 0x3FFF.
pub const MEM_SIZE: usize = 0x4000;
/// Where every guest blob is loaded and where the vCPU starts.
pub const ENTRY: u64 = 0x1000;

/// guests/hello.asm: prints the digit al+bl and a newline to port 0x3f8, then halts.
pub const HELLO: &[u8] = &[
    0xba, 0xf8, 0x03, 0x00, 0xd8, 0x04, 0x30, 0xee, 0xb0, 0x0a, 0xee, 0xf4,
];

/// guests/counter.asm: increments the byte at COUNTER_ADDR, writes it to port 0x10, halts.
pub const COUNTER: &[u8] = &[
    0xa0, 0x00, 0x20, 0xfe, 0xc0, 0xa2, 0x00, 0x20, 0xe6, 0x10, 0xf4,
];
/// The byte COUNTER increments.
pub const COUNTER_ADDR: u64 = 0x2000;

/// guests/mmio_write.asm: writes 1 to 0x8000 (past the end of memory), then halts.
pub const MMIO_WRITE: &[u8] = &[0xc6, 0x06, 0x00, 0x80, 0x01, 0xf4];

/// Upper bound on exits in one run_to_stop, so a guest that never halts fails the test instead of hanging it.
const MAX_EXITS: usize = 10_000;

/// New 16 KiB VM with `code` at ENTRY and the vCPU in real mode at ENTRY.
pub fn vm_with(code: &[u8]) -> Vm {
    let mut vm = Vm::new(MEM_SIZE).expect("Vm::new");
    vm.write_memory(ENTRY, code).expect("write_memory");
    vm.set_real_mode_entry(ENTRY).expect("set_real_mode_entry");
    vm
}

/// Set rax and rbx, leaving every other register as it is.
pub fn set_rax_rbx(vm: &mut Vm, rax: u64, rbx: u64) {
    let mut regs = vm.regs().expect("regs");
    regs.rax = rax;
    regs.rbx = rbx;
    vm.set_regs(&regs).expect("set_regs");
}

/// Call run() until Hlt or anything that is not IoOut/MmioWrite. Return every exit seen, including the last.
pub fn run_to_stop(vm: &mut Vm) -> Vec<Exit> {
    let mut exits = Vec::new();
    for _ in 0..MAX_EXITS {
        let exit = vm.run().expect("run");
        let keep_going = matches!(exit, Exit::IoOut { .. } | Exit::MmioWrite { .. });
        exits.push(exit);
        if !keep_going {
            return exits;
        }
    }
    panic!(
        "guest did not stop within {MAX_EXITS} exits: last ones {:?}",
        &exits[exits.len() - 3..]
    );
}

/// The bytes the guest wrote to `port`, in order, across all IoOut exits.
pub fn port_output(exits: &[Exit], port: u16) -> Vec<u8> {
    exits
        .iter()
        .filter_map(|e| match e {
            Exit::IoOut { port: p, data } if *p == port => Some(data.as_slice()),
            _ => None,
        })
        .flatten()
        .copied()
        .collect()
}
