use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("Trường `{field}` không hợp lệ: {reason}")]
    InvalidName { field: String, reason: String },
    #[error("Tên hồ sơ chỉ được dùng chữ không dấu, số và dấu gạch ngang")]
    NonAscii,
    #[error("Tên hồ sơ cần {expected} trường ngăn cách bằng dấu '-', nhận được {got}")]
    WrongFieldCount { expected: usize, got: usize },
}
