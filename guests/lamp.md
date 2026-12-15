# Lamp recovery fixture

This is an original replacement for the unavailable snapshot-lab fixture.
Its program and report encodings are local to this repository. The four
known answers live in `tests/lamp.rs`. The binary lets tests run without NASM.
Rebuild it from the repository root with
`nasm -f bin guests/lamp.asm -o guests/lamp.bin`.

Use 32 KiB of real-mode RAM, entry 0x1000, input 0x2000, lamp byte 0x2100,
report 0x2200 and stack top 0x8000. Capture the clean root before delivery.
Each instruction costs one logical tick, including the stop character.
T toggles the lamp, R appends its ASCII digit, F triggers a divide error
handled through vector zero, L repeats itself, and . stops. At most eight
ticks execute. Every path ends at HLT. The one-second host deadline protects
against a stuck guest independently of this logical limit.

| Program | Result | Ticks | Output | Final lamp |
|---|---|---:|---|---:|
| TR. | Complete | 3 | 1 | 1 |
| TF | Handled fault | 2 | Empty | 1 |
| TRL | Logical limit | 8 | 1 | 1 |
| R. | Clean probe | 2 | 0 | 0 |

The report occupies 58 bytes. Multi-byte fields use little-endian order.

| Byte offsets | Meaning |
|---|---|
| 0 | Complete (0), handled fault (1), logical limit (2) |
| 1 | Ticks used |
| 2–3 | Entry and final lamp bytes |
| 4–5 | Entry x87 control word |
| 6–7 | Final x87 control word |
| 8–9 | Entry BX |
| 10–11 | Entry ES selector |
| 12 | Handled fault count |
| 13 | Output length |
| 14–57 | ASCII output with zero padding |

Each case leaves BX and ES at 0x1234 and changes the x87 control word to
0x077f. Before FPU restoration was added, the first probe after TR. differed
at byte 5 (0x07 instead of 0x03). The no-restore control deliberately retains
these changes. A separate root uses 0x0b7f to distinguish restoration from
initialization. The handled fault returns through IRET before HLT. These tests
do not exercise snapshots taken during fault delivery or interrupted I/O.
