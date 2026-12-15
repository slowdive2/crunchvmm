//! Original real-mode restoration fixture. See guests/lamp.md.
use crunchvmm::{Exit, Vm};
use std::time::Duration;

const ENTRY: u64 = 0x1000;
const INPUT: u64 = 0x2000;
const REPORT: u64 = 0x2200;
type Report = [u8; 58];

struct Case {
    program: &'static [u8],
    status: u8,
    ticks: u8,
    lamp: u8,
    output: &'static [u8],
}

const PROBE: Case = Case {
    program: b"R.",
    status: 0,
    ticks: 2,
    lamp: 0,
    output: b"0",
};
const CASES: &[Case] = &[
    Case {
        program: b"TR.",
        status: 0,
        ticks: 3,
        lamp: 1,
        output: b"1",
    },
    Case {
        program: b"TF",
        status: 1,
        ticks: 2,
        lamp: 1,
        output: b"",
    },
    Case {
        program: b"TRL",
        status: 2,
        ticks: 8,
        lamp: 1,
        output: b"1",
    },
    PROBE,
];

fn expected(case: &Case) -> Report {
    let mut bytes = [0; 58];
    bytes[0] = case.status;
    bytes[1] = case.ticks;
    bytes[3] = case.lamp;
    bytes[4..6].copy_from_slice(&0x037fu16.to_le_bytes());
    bytes[6..8].copy_from_slice(&0x077fu16.to_le_bytes());
    bytes[12] = u8::from(case.status == 1);
    bytes[13] = case.output.len() as u8;
    bytes[14..14 + case.output.len()].copy_from_slice(case.output);
    bytes
}

fn fresh() -> Vm {
    let mut vm = Vm::new(32 * 1024).unwrap();
    vm.write_memory(ENTRY, include_bytes!("../guests/lamp.bin"))
        .unwrap();
    vm.set_real_mode_entry(ENTRY).unwrap();
    vm
}

fn execute(vm: &mut Vm, case: &Case) -> Report {
    vm.set_budget(Some(Duration::from_secs(1))).unwrap();
    vm.write_memory(INPUT, case.program).unwrap();
    let exit = vm.run().unwrap();
    vm.set_budget(None).unwrap();
    assert_eq!(exit, Exit::Hlt);
    let mut bytes = [0; 58];
    vm.read_memory(REPORT, &mut bytes).unwrap();
    bytes
}

fn check(vm: &mut Vm, case: &Case) {
    let actual = execute(vm, case);
    let wanted = expected(case);
    if let Some(i) = actual.iter().zip(wanted).position(|(a, b)| *a != b) {
        panic!(
            "{}: first mismatch at report byte {i}: got {:#04x}, expected {:#04x}",
            std::str::from_utf8(case.program).unwrap(),
            actual[i],
            wanted[i]
        );
    }
}

#[test]
fn fresh_starts_match_known_answers() {
    for case in CASES {
        check(&mut fresh(), case);
    }
}

#[test]
fn full_restore_matches_known_answers_and_isolates_probe() {
    let mut vm = fresh();
    let root = vm.snapshot().unwrap();
    for case in CASES {
        vm.restore(&root).unwrap();
        check(&mut vm, case);
        vm.restore(&root).unwrap();
        check(&mut vm, &PROBE);
    }
}

#[test]
fn restarting_without_restore_exposes_previous_state() {
    let mut vm = fresh();
    check(&mut vm, &CASES[0]);
    vm.set_real_mode_entry(ENTRY).unwrap();
    let mut dirty = expected(&PROBE);
    dirty[2..4].copy_from_slice(&[1, 1]);
    dirty[4..6].copy_from_slice(&0x077fu16.to_le_bytes());
    dirty[8..10].copy_from_slice(&0x1234u16.to_le_bytes());
    dirty[10..12].copy_from_slice(&0x1234u16.to_le_bytes());
    dirty[14] = b'1';
    assert_eq!(execute(&mut vm, &PROBE), dirty);
}

#[test]
fn restore_preserves_a_nondefault_x87_control_word() {
    let mut vm = fresh();
    // fldcw [0x3005]; hlt; dw 0x0b7f
    vm.write_memory(0x3000, &[0xd9, 0x2e, 0x05, 0x30, 0xf4, 0x7f, 0x0b])
        .unwrap();
    vm.set_real_mode_entry(0x3000).unwrap();
    vm.set_budget(Some(Duration::from_secs(1))).unwrap();
    assert_eq!(vm.run().unwrap(), Exit::Hlt);
    vm.set_budget(None).unwrap();
    vm.set_real_mode_entry(ENTRY).unwrap();
    let root = vm.snapshot().unwrap();
    let mut wanted = expected(&PROBE);
    wanted[4..6].copy_from_slice(&0x0b7fu16.to_le_bytes());
    assert_eq!(execute(&mut vm, &PROBE), wanted);
    vm.restore(&root).unwrap();
    assert_eq!(execute(&mut vm, &PROBE), wanted);
}

#[test]
fn restore_after_interrupting_a_dirty_guest() {
    let mut vm = fresh();
    let root = vm.snapshot().unwrap();
    // Dirty the same state the lamp probe inspects, then spin.
    let spin = [
        0xc6, 0x06, 0x00, 0x21, 1, // mov byte [0x2100], 1
        0xbb, 0x34, 0x12, // mov bx, 0x1234
        0x8e, 0xc3, // mov es, bx
        0xd9, 0x2e, 0x00, 0x20, // fldcw [0x2000]
        0xe6, 0x10, // out 0x10, al (confirm setup finished)
        0xeb, 0xfe, // jmp $
    ];
    for _ in 0..100 {
        vm.write_memory(ENTRY, &spin).unwrap();
        vm.write_memory(INPUT, &0x077fu16.to_le_bytes()).unwrap();
        vm.set_budget(Some(Duration::from_secs(1))).unwrap();
        assert!(matches!(vm.run().unwrap(), Exit::IoOut { .. }));
        vm.set_budget(Some(Duration::from_millis(2))).unwrap();
        assert_eq!(vm.run().unwrap(), Exit::BudgetExpired);
        vm.restore(&root).unwrap();
        check(&mut vm, &PROBE);
        vm.restore(&root).unwrap();
    }
}
