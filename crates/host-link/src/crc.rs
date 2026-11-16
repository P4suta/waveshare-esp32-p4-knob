//! The 32-bit cyclic redundancy check of the Ethernet standard, which closes each frame.

const POLYNOMIAL: u32 = 0xEDB8_8320;
const TABLE: [u32; 256] = table();

const fn table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut index = 0;
    while index < table.len() {
        let mut value = index as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 {
                (value >> 1) ^ POLYNOMIAL
            } else {
                value >> 1
            };
            bit += 1;
        }
        table[index] = value;
        index += 1;
    }
    table
}

/// The check of the bytes, with the reflected polynomial `0xEDB88320`, an initial value of all ones, and a final inversion.
#[must_use]
pub const fn crc32(bytes: &[u8]) -> u32 {
    let mut check = !0_u32;
    let mut index = 0;
    while index < bytes.len() {
        check = (check >> 8) ^ TABLE[((check ^ bytes[index] as u32) & 0xFF) as usize];
        index += 1;
    }
    !check
}
