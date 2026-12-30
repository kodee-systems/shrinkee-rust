use crate::error::ApiError;
use crate::options::{ManyOptions, Operation, ProcessOptions, ResizeOptions};

/// The endpoint and the form fields of one image job, checked before anything is sent.
#[derive(Clone)]
pub(crate) struct Job {
    pub path: &'static str,
    pub fields: Vec<(&'static str, String)>,
}

impl Job {
    pub fn process(path: &'static str, options: &ProcessOptions) -> Result<Self, ApiError> {
        check_format(options.format.as_deref())?;
        check_quality(options.quality)?;
        check_positive("max_width", options.max_width)?;
        check_positive("max_height", options.max_height)?;
        let mut job = Self {
            path,
            fields: Vec::new(),
        };
        job.add("format", options.format.clone());
        job.add("quality", options.quality);
        job.add("max_width", options.max_width);
        job.add("max_height", options.max_height);
        Ok(job)
    }

    pub fn resize(options: &ResizeOptions) -> Result<Self, ApiError> {
        if options.width.is_none() && options.height.is_none() {
            return Err(ApiError::invalid("resize requires width or height"));
        }
        check_positive("width", options.width)?;
        check_positive("height", options.height)?;
        check_resize_mode(options.resize_mode.as_deref())?;
        check_format(options.format.as_deref())?;
        check_quality(options.quality)?;
        let mut job = Self {
            path: "/v1/resize",
            fields: Vec::new(),
        };
        job.add("width", options.width);
        job.add("height", options.height);
        job.add("resize_mode", options.resize_mode.clone());
        job.add("format", options.format.clone());
        job.add("quality", options.quality);
        Ok(job)
    }

    /// The job that `process_many` runs on each file. An option of the other operation is refused:
    /// the images would be billed without it.
    pub fn many(options: &ManyOptions) -> Result<Self, ApiError> {
        let format = options.format.clone();
        let quality = options.quality;
        match options.operation {
            Operation::Optimize => {
                if options.width.is_some() || options.height.is_some() || options.resize_mode.is_some() {
                    return Err(ApiError::invalid(
                        "width, height and resize_mode belong to Operation::Resize",
                    ));
                }
                Self::process(
                    "/v1/optimize",
                    &ProcessOptions {
                        format,
                        quality,
                        max_width: options.max_width,
                        max_height: options.max_height,
                        idempotency_key: None,
                    },
                )
            }
            Operation::Resize => {
                if options.max_width.is_some() || options.max_height.is_some() {
                    return Err(ApiError::invalid(
                        "max_width and max_height belong to Operation::Optimize",
                    ));
                }
                Self::resize(&ResizeOptions {
                    width: options.width,
                    height: options.height,
                    resize_mode: options.resize_mode.clone(),
                    format,
                    quality,
                    idempotency_key: None,
                })
            }
        }
    }

    fn add(&mut self, name: &'static str, value: Option<impl ToString>) {
        if let Some(value) = value {
            self.fields.push((name, value.to_string()));
        }
    }
}

fn check_format(format: Option<&str>) -> Result<(), ApiError> {
    match format {
        None | Some("webp" | "avif" | "jpeg" | "png" | "jxl") => Ok(()),
        Some(_) => Err(ApiError::invalid("format must be webp, avif, jpeg, png or jxl")),
    }
}

fn check_resize_mode(mode: Option<&str>) -> Result<(), ApiError> {
    match mode {
        None | Some("fit" | "cover" | "contain" | "inside" | "outside") => Ok(()),
        Some(_) => Err(ApiError::invalid(
            "resize_mode must be fit, cover, contain, inside or outside",
        )),
    }
}

fn check_quality(quality: Option<u8>) -> Result<(), ApiError> {
    match quality {
        Some(value) if !(1..=100).contains(&value) => {
            Err(ApiError::invalid("quality must be an integer from 1 to 100"))
        }
        _ => Ok(()),
    }
}

fn check_positive(name: &str, value: Option<u32>) -> Result<(), ApiError> {
    match value {
        Some(0) => Err(ApiError::invalid(format!("{name} must be a positive integer"))),
        _ => Ok(()),
    }
}
