/// The largest file the API takes: 50 MiB.
pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;

/// The largest picture in pixels, width times height: 33,554,432.
pub const MAX_PIXELS: u64 = 2048 * 65536 / 4;

/// The longest side in pixels.
pub const MAX_DIMENSION: u32 = 16_384;

/// The quality the API uses when none is given.
pub const DEFAULT_QUALITY: u8 = 75;
