/// A usage from the consumer page, sent as one 16-bit value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsumerUsage(u16);

impl ConsumerUsage {
    pub const VOLUME_INCREMENT: Self = Self(0x00E9);
    pub const RELEASED: Self = Self(0);

    /// The report identifier that the USB descriptor and the Bluetooth report map share.
    pub const REPORT: u8 = 2;
    pub const REPORT_BYTES: usize = 2;

    #[must_use]
    pub const fn bytes(self) -> [u8; Self::REPORT_BYTES] {
        self.0.to_le_bytes()
    }
}
