use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Bốn trạng thái của hồ sơ theo ISO 19650.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Wip,
    Shared,
    Published,
    Archived,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Wip => "wip",
            State::Shared => "shared",
            State::Published => "published",
            State::Archived => "archived",
        }
    }
}

impl std::str::FromStr for State {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "wip" => Ok(State::Wip),
            "shared" => Ok(State::Shared),
            "published" => Ok(State::Published),
            "archived" => Ok(State::Archived),
            other => Err(DomainError::UnknownState(other.to_string())),
        }
    }
}

/// Mã mục đích sử dụng hợp lệ cho trạng thái đích.
pub fn suitability_valid(state: State, code: &str) -> bool {
    let b = code.as_bytes();
    match state {
        State::Wip => code == "S0",
        State::Shared => matches!(code, "S1" | "S2" | "S3" | "S4"),
        State::Published | State::Archived => {
            b.len() == 2 && (b[0] == b'A' || b[0] == b'B') && (b'1'..=b'9').contains(&b[1])
        }
    }
}

/// Kiểm tra một bước chuyển trạng thái cùng mã mục đích.
/// Khi lưu trữ, mã mục đích được giữ nguyên từ phiên bản trước.
pub fn check_transition(from: State, to: State, suitability: &str) -> Result<(), DomainError> {
    use State::*;
    let allowed = matches!(
        (from, to),
        (Wip, Shared)
            | (Shared, Wip)
            | (Shared, Published)
            | (Published, Archived)
            | (Shared, Archived)
    );
    if !allowed {
        return Err(DomainError::InvalidTransition { from, to });
    }
    let ok = match to {
        Archived => true,
        _ => suitability_valid(to, suitability),
    };
    if !ok {
        return Err(DomainError::InvalidSuitability(suitability.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_transitions() {
        assert!(check_transition(State::Wip, State::Shared, "S2").is_ok());
        assert!(check_transition(State::Shared, State::Wip, "S0").is_ok());
        assert!(check_transition(State::Shared, State::Published, "A1").is_ok());
        assert!(check_transition(State::Published, State::Archived, "A1").is_ok());
    }

    #[test]
    fn forbidden_transitions() {
        assert!(check_transition(State::Wip, State::Published, "A1").is_err());
        assert!(check_transition(State::Archived, State::Wip, "S0").is_err());
        assert!(matches!(
            check_transition(State::Wip, State::Shared, "A1"),
            Err(DomainError::InvalidSuitability(_))
        ));
        assert!(check_transition(State::Shared, State::Published, "A0").is_err());
    }

    #[test]
    fn state_roundtrip() {
        for s in [State::Wip, State::Shared, State::Published, State::Archived] {
            assert_eq!(s.as_str().parse::<State>().unwrap(), s);
        }
    }
}
