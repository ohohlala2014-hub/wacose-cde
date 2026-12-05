//! Quy tắc nghiệp vụ CDE theo ISO 19650, không phụ thuộc I/O.
pub mod error;
pub mod lifecycle;
pub mod naming;
pub mod revision;
pub mod role;

pub use error::DomainError;
pub use lifecycle::{check_transition, suitability_valid, State};
pub use naming::{DocumentName, NamingField, NamingScheme};
pub use revision::{next_revision, Revision, RevisionHistory};
pub use role::{role_allows, Action, Role};
