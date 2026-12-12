//! The main thread must have room to dispatch a command that carries a `Document` (#175). Only a
//! release build moves the command future through the stack, and CI does not run the e2e smoke, so
//! the reserve is read from the PE header.

#![cfg(all(windows, target_env = "msvc"))]

const MINIMUM_RESERVE: u64 = 8 * 1024 * 1024;

#[test]
fn executable_reserves_stack_to_dispatch_document_commands() {
    let executable = std::fs::read(env!("CARGO_BIN_EXE_aimob-desktop")).unwrap();
    let pe_header = u32::from_le_bytes(executable[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(&executable[pe_header..pe_header + 4], b"PE\0\0");
    // Signature (4) and COFF header (20) precede the optional header.
    let optional_header = pe_header + 24;
    assert_eq!(executable[optional_header..optional_header + 2], [0x0b, 0x02], "PE32+");
    let reserve_field = optional_header + 72;
    let reserve =
        u64::from_le_bytes(executable[reserve_field..reserve_field + 8].try_into().unwrap());
    assert!(reserve >= MINIMUM_RESERVE, "SizeOfStackReserve = {reserve}");
}
