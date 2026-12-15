//! Local microbenchmarks. Run with cargo run --release --example costs.
//! Each row reports the median and range of nine warmed batch means.
use crunchvmm::{Exit, Vm};
use std::hint::black_box;
use std::time::{Duration, Instant};

fn measure(label: &str, count: u32, mut operation: impl FnMut()) {
    operation();
    let mut samples = [0; 9];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..count {
            operation();
        }
        *sample = start.elapsed().as_nanos() / u128::from(count);
    }
    samples.sort_unstable();
    println!(
        "{label:30} {:>9} ns  [{}..{}]",
        samples[4], samples[0], samples[8]
    );
}

fn main() {
    const SMALL: usize = 32 * 1024;
    measure("create + drop (32 KiB)", 10, || {
        drop(black_box(Vm::new(SMALL).unwrap()))
    });
    let mut vm = Vm::new(SMALL).unwrap();
    measure("create + drop with peer alive", 10, || {
        drop(black_box(Vm::new(SMALL).unwrap()))
    });
    for (size, iterations) in [(SMALL, 5000), (1024 * 1024, 500), (16 * 1024 * 1024, 20)] {
        let mut vm = Vm::new(size).unwrap();
        let bytes = vec![0x55; size];
        vm.write_memory(0, &bytes).unwrap();
        vm.set_real_mode_entry(0).unwrap();
        let root = vm.snapshot().unwrap();
        let kib = size / 1024;
        measure(&format!("RAM copy ({kib} KiB)"), iterations, || {
            black_box(&mut vm)
                .write_memory(0, black_box(&bytes))
                .unwrap();
        });
        measure(&format!("restore ({kib} KiB)"), iterations, || {
            vm.restore(black_box(&root)).unwrap();
        });
    }

    vm.set_real_mode_entry(0).unwrap();
    measure("arm + cancel timer", 5000, || {
        vm.set_budget(Some(Duration::from_secs(1))).unwrap();
        vm.set_budget(None).unwrap();
    });
    vm.write_memory(0, &[0xf4]).unwrap();
    let halt = vm.snapshot().unwrap();
    measure("restore + HLT", 5000, || {
        vm.restore(&halt).unwrap();
        assert_eq!(vm.run().unwrap(), Exit::Hlt);
    });
    vm.write_memory(0, &[0xe6, 0x10, 0xf4]).unwrap();
    vm.set_real_mode_entry(0).unwrap();
    let output = vm.snapshot().unwrap();
    measure("restore + OUT + HLT", 5000, || {
        vm.restore(&output).unwrap();
        assert!(matches!(vm.run().unwrap(), Exit::IoOut { .. }));
        assert_eq!(vm.run().unwrap(), Exit::Hlt);
    });
}
