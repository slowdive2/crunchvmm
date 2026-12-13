use crunchvmm::{Exit, Vm};

fn main() {
    pub const HELLO: &[u8] = &[
        0xba, 0xf8, 0x03, 0x00, 0xd8, 0x04, 0x30, 0xee, 0xb0, 0x0a, 0xee, 0xf4,
    ];

    let mut vm = match Vm::new(4096) {
        Ok(vm) => vm,
        Err(e) => {
            eprintln!("error creating vm: {e}");
            return;
        }
    };
    let mut regs = vm.regs().unwrap();
    regs.rax = 6;
    regs.rbx = 7;
    vm.set_regs(&regs).unwrap();
    vm.write_memory(0, HELLO).unwrap();
    vm.set_real_mode_entry(0).unwrap();
    loop {
        match vm.run() {
            Ok(Exit::IoOut { port, data }) => {
                println!("io out on port {port:#06x}");
                println!(".. data: {data:02x?}");
            }
            Ok(Exit::Hlt) => {
                println!("guest halted");
                break;
            }
            Ok(exit) => {
                println!("unexpected exit: {exit:?}");
                break;
            }
            Err(e) => {
                eprintln!("error: {e:?}");
                break;
            }
        }
    }
}
