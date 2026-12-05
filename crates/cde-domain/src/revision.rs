use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{DomainError, State};

/// Mã phiên bản: P01.01 (sơ bộ, cho WIP và Shared) hoặc C01 (hợp đồng, khi phát hành).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Revision {
    Preliminary { major: u16, minor: u16 },
    Contractual { major: u16 },
}

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Revision::Preliminary { major, minor } => write!(f, "P{major:02}.{minor:02}"),
            Revision::Contractual { major } => write!(f, "C{major:02}"),
        }
    }
}

impl FromStr for Revision {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || DomainError::InvalidRevision(s.to_string());
        if let Some(rest) = s.strip_prefix('P') {
            let (a, b) = rest.split_once('.').ok_or_else(bad)?;
            Ok(Revision::Preliminary {
                major: a.parse().map_err(|_| bad())?,
                minor: b.parse().map_err(|_| bad())?,
            })
        } else if let Some(rest) = s.strip_prefix('C') {
            Ok(Revision::Contractual {
                major: rest.parse().map_err(|_| bad())?,
            })
        } else {
            Err(bad())
        }
    }
}

impl TryFrom<String> for Revision {
    type Error = DomainError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<Revision> for String {
    fn from(r: Revision) -> Self {
        r.to_string()
    }
}

/// Mã phiên bản kế tiếp khi tạo một phiên bản mới ở trạng thái `target`.
/// `prev` là phiên bản mới nhất của hồ sơ. Sau khi phát hành C(n),
/// phiên bản sơ bộ mới bắt đầu từ P(n+1).01.
pub fn next_revision(prev: Option<&Revision>, target: State) -> Revision {
    use Revision::*;
    match (prev, target) {
        (None, State::Published) => Contractual { major: 1 },
        (None, _) => Preliminary { major: 1, minor: 1 },
        (Some(Preliminary { major, minor }), State::Wip) => Preliminary {
            major: *major,
            minor: minor + 1,
        },
        (Some(Preliminary { major, .. }), State::Shared) => Preliminary {
            major: major + 1,
            minor: 1,
        },
        (Some(Preliminary { .. }), State::Published) => Contractual { major: 1 },
        (Some(Contractual { major }), State::Published) => Contractual { major: major + 1 },
        (Some(Contractual { major }), State::Wip | State::Shared) => Preliminary {
            major: major + 1,
            minor: 1,
        },
        (Some(r), State::Archived) => r.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> Revision {
        s.parse().unwrap()
    }

    #[test]
    fn first_wip_is_p01_01() {
        assert_eq!(next_revision(None, State::Wip).to_string(), "P01.01");
    }
    #[test]
    fn new_wip_bumps_minor() {
        assert_eq!(
            next_revision(Some(&r("P01.03")), State::Wip).to_string(),
            "P01.04"
        );
    }
    #[test]
    fn share_bumps_major() {
        assert_eq!(
            next_revision(Some(&r("P01.03")), State::Shared).to_string(),
            "P02.01"
        );
    }
    #[test]
    fn first_publish_is_c01() {
        assert_eq!(
            next_revision(Some(&r("P02.01")), State::Published).to_string(),
            "C01"
        );
    }
    #[test]
    fn republish_bumps_c() {
        assert_eq!(
            next_revision(Some(&r("C01")), State::Published).to_string(),
            "C02"
        );
    }
    #[test]
    fn archive_keeps_code() {
        assert_eq!(
            next_revision(Some(&r("C02")), State::Archived).to_string(),
            "C02"
        );
    }
    #[test]
    fn rejects_garbage() {
        assert!("X01".parse::<Revision>().is_err());
        assert!("P01".parse::<Revision>().is_err());
    }
}
