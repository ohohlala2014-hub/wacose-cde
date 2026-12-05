//! Quy tắc nghiệp vụ CDE theo ISO 19650, không phụ thuộc I/O.
pub mod error;
pub mod naming;

pub use error::DomainError;
pub use naming::{DocumentName, NamingField, NamingScheme};
