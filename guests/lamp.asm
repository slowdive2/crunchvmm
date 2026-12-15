; Assemble from the repository root with nasm -f bin guests/lamp.asm -o guests/lamp.bin
bits 16
org 0x1000
%define INPUT  0x2000
%define LAMP   0x2100
%define REPORT 0x2200

    mov sp, 0x8000
    mov [REPORT+8], bx
    mov [REPORT+10], es
    fnstcw [REPORT+4]
    xor ax, ax
    mov es, ax
    cld
    ; Clear the output and counters even on the no-restore control.
    mov di, REPORT+12
    mov cx, 46
    rep stosb
    mov [REPORT], ax
    mov al, [LAMP]
    mov [REPORT+2], al
    mov word [0], fault
    mov word [2], 0
    mov si, INPUT
    mov di, REPORT+14
    mov cx, 8
next:
    inc byte [REPORT+1]
    lodsb
    cmp al, 'T'
    je toggle
    cmp al, 'R'
    je read
    cmp al, 'F'
    je divide
    cmp al, 'L'
    jne finish               ; '.' ends the program
    dec si                   ; repeat until the logical limit
    jmp step
toggle:
    xor byte [LAMP], 1
    jmp step
read:
    mov al, [LAMP]
    add al, '0'
    stosb
    inc byte [REPORT+13]
step:
    loop next
    mov byte [REPORT], 2
    jmp finish
divide:
    xor dx, dx
    div dl                   ; #DE, handled through IVT vector 0
    jmp finish
fault:
    mov bp, sp
    mov word [ss:bp], finish ; resume at finish instead of retrying DIV
    inc byte [REPORT+12]
    mov byte [REPORT], 1
    iret
finish:
    mov al, [LAMP]
    mov [REPORT+3], al
    ; Leave distinct state behind on every path.
    mov bx, 0x1234
    mov es, bx
    fldcw [changed_cw]
    fnstcw [REPORT+6]
    hlt
changed_cw: dw 0x077f
