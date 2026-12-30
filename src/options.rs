/// What [`Client::optimize`](crate::Client::optimize) and [`Client::process`](crate::Client::process) do.
#[derive(Debug, Clone, Default)]
pub struct ProcessOptions {
    /// `webp`, `avif`, `jpeg`, `png` or `jxl`. Default: the input format.
    pub format: Option<String>,
    /// 1 to 100. Default 75.
    pub quality: Option<u8>,
    /// The largest width in pixels.
    pub max_width: Option<u32>,
    /// The largest height in pixels.
    pub max_height: Option<u32>,
    /// Your own key for this job, 8 to 128 characters. Default: a new key for each call.
    pub idempotency_key: Option<String>,
}

/// What [`Client::resize`](crate::Client::resize) does. Set a width, a height or both.
#[derive(Debug, Clone, Default)]
pub struct ResizeOptions {
    /// The target width in pixels.
    pub width: Option<u32>,
    /// The target height in pixels.
    pub height: Option<u32>,
    /// `fit` (default), `cover`, `contain`, `inside` or `outside`.
    pub resize_mode: Option<String>,
    /// `webp`, `avif`, `jpeg`, `png` or `jxl`. Default: the input format.
    pub format: Option<String>,
    /// 1 to 100. Default 75.
    pub quality: Option<u8>,
    /// Your own key for this job, 8 to 128 characters. Default: a new key for each call.
    pub idempotency_key: Option<String>,
}

/// What [`Client::process_many`](crate::Client::process_many) does with each file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Operation {
    /// The same as [`Client::optimize`](crate::Client::optimize).
    #[default]
    Optimize,
    /// The same as [`Client::resize`](crate::Client::resize).
    Resize,
}

/// The options of [`Client::process_many`](crate::Client::process_many), the same for every file.
#[derive(Debug, Clone)]
pub struct ManyOptions {
    /// Optimize (default) or resize.
    pub operation: Operation,
    /// Images sent at the same time, 1 to 16. Default 4.
    pub concurrency: usize,
    /// `webp`, `avif`, `jpeg`, `png` or `jxl`. Default: the input format.
    pub format: Option<String>,
    /// 1 to 100. Default 75.
    pub quality: Option<u8>,
    /// The largest width in pixels, for [`Operation::Optimize`].
    pub max_width: Option<u32>,
    /// The largest height in pixels, for [`Operation::Optimize`].
    pub max_height: Option<u32>,
    /// The target width in pixels, for [`Operation::Resize`].
    pub width: Option<u32>,
    /// The target height in pixels, for [`Operation::Resize`].
    pub height: Option<u32>,
    /// The resize mode, for [`Operation::Resize`].
    pub resize_mode: Option<String>,
}

impl Default for ManyOptions {
    fn default() -> Self {
        Self {
            operation: Operation::default(),
            concurrency: 4,
            format: None,
            quality: None,
            max_width: None,
            max_height: None,
            width: None,
            height: None,
            resize_mode: None,
        }
    }
}
