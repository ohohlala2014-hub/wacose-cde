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

/// Các mã lớn nhất đã dùng trong một hồ sơ, để mã mới không bao giờ trùng mã cũ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RevisionHistory {
    pub max_preliminary_major: u16,
    pub max_contractual: u16,
}

impl RevisionHistory {
    pub fn from_revisions<'a>(revs: impl IntoIterator<Item = &'a Revision>) -> Self {
        let mut h = Self::default();
        for r in revs {
            match r {
                Revision::Preliminary { major, .. } => {
                    h.max_preliminary_major = h.max_preliminary_major.max(*major)
                }
                Revision::Contractual { major } => {
                    h.max_contractual = h.max_contractual.max(*major)
                }
            }
        }
        h
    }
}

/// Mã phiên bản kế tiếp khi tạo một phiên bản mới ở trạng thái `target`.
/// `prev` là phiên bản được chuyển từ đó (hoặc phiên bản mới nhất khi tải lên).
/// - WIP sau một phiên bản sơ bộ: tăng số phụ (P02.01 → P02.02).
/// - WIP sau khi phát hành, và mọi lần chia sẻ: số chính mới (P(max+1).01).
/// - Phát hành: C(max+1), không bao giờ dùng lại số C cũ.
/// - Lưu trữ: giữ nguyên mã.
pub fn next_revision(prev: Option<&Revision>, target: State, hist: RevisionHistory) -> Revision {
    use Revision::*;
    let new_major = Preliminary {
        major: hist.max_preliminary_major + 1,
        minor: 1,
    };
    match (prev, target) {
        (_, State::Published) => Contractual {
            major: hist.max_contractual + 1,
        },
        (Some(r), State::Archived) => r.clone(),
        (Some(Preliminary { major, minor }), State::Wip) => Preliminary {
            major: *major,
            minor: minor + 1,
        },
        (None, _) | (Some(Contractual { .. }), State::Wip) | (_, State::Shared) => new_major,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> Revision {
        s.parse().unwrap()
    }

    fn h(revs: &[&str]) -> RevisionHistory {
        let v: Vec<Revision> = revs.iter().map(|s| r(s)).collect();
        RevisionHistory::from_revisions(&v)
    }

    fn next(prev: Option<&str>, target: State, history: &[&str]) -> String {
        next_revision(prev.map(r).as_ref(), target, h(history)).to_string()
    }

    #[test]
    fn first_wip_is_p01_01() {
        assert_eq!(next(None, State::Wip, &[]), "P01.01");
    }
    #[test]
    fn new_wip_bumps_minor() {
        assert_eq!(next(Some("P01.03"), State::Wip, &["P01.03"]), "P01.04");
    }
    #[test]
    fn share_bumps_major() {
        assert_eq!(next(Some("P01.03"), State::Shared, &["P01.03"]), "P02.01");
    }
    #[test]
    fn first_publish_is_c01() {
        assert_eq!(
            next(Some("P02.01"), State::Published, &["P01.01", "P02.01"]),
            "C01"
        );
    }
    #[test]
    fn republish_bumps_c() {
        assert_eq!(next(Some("C01"), State::Published, &["C01"]), "C02");
    }
    #[test]
    fn second_publish_cycle_never_reuses_c01() {
        // C01 → tải WIP mới → chia sẻ → phát hành lần hai phải là C02
        let hist = ["P01.01", "P02.01", "C01"];
        assert_eq!(next(Some("C01"), State::Wip, &hist), "P03.01");
        let hist = ["P01.01", "P02.01", "C01", "P03.01"];
        assert_eq!(next(Some("P03.01"), State::Shared, &hist), "P04.01");
        let hist = ["P01.01", "P02.01", "C01", "P03.01", "P04.01"];
        assert_eq!(next(Some("P04.01"), State::Published, &hist), "C02");
    }
    #[test]
    fn archive_keeps_code() {
        assert_eq!(next(Some("C02"), State::Archived, &["C02"]), "C02");
    }
    #[test]
    fn rejects_garbage() {
        assert!("X01".parse::<Revision>().is_err());
        assert!("P01".parse::<Revision>().is_err());
    }
}
