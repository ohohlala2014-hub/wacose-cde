use thiserror::Error;

use crate::State;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("{}: {reason}", crate::naming::field_label(field))]
    InvalidName { field: String, reason: String },
    #[error("Tên hồ sơ chỉ được dùng chữ không dấu, số và dấu gạch ngang")]
    NonAscii,
    #[error("Tên hồ sơ cần {expected} trường ngăn cách bằng dấu '-', nhận được {got}")]
    WrongFieldCount { expected: usize, got: usize },
    #[error("Không thể chuyển từ trạng thái {from:?} sang {to:?}")]
    InvalidTransition { from: State, to: State },
    #[error("Mã mục đích sử dụng '{0}' không hợp lệ cho trạng thái này")]
    InvalidSuitability(String),
    #[error("Chỉ được thao tác trên phiên bản mới nhất của hồ sơ")]
    NotLatestVersion,
    #[error("Mã phiên bản '{0}' không hợp lệ")]
    InvalidRevision(String),
    #[error("Trạng thái '{0}' không tồn tại")]
    UnknownState(String),
    #[error("Vai trò '{0}' không tồn tại")]
    UnknownRole(String),
}
