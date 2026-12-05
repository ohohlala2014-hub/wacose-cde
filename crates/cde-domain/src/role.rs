use serde::{Deserialize, Serialize};

use crate::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Admin,
    Lead,
    Member,
    Viewer,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Lead => "lead",
            Role::Member => "member",
            Role::Viewer => "viewer",
        }
    }
}

impl std::str::FromStr for Role {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "admin" => Ok(Role::Admin),
            "lead" => Ok(Role::Lead),
            "member" => Ok(Role::Member),
            "viewer" => Ok(Role::Viewer),
            other => Err(DomainError::UnknownRole(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ViewShared,
    ViewWip,
    Upload,
    Share,
    Publish,
    Archive,
    ManageMembers,
}

pub fn role_allows(role: Role, action: Action) -> bool {
    use Action::*;
    match role {
        Role::Admin => true,
        Role::Lead => action != ManageMembers,
        Role::Member => matches!(action, ViewShared | ViewWip | Upload),
        Role::Viewer => action == ViewShared,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles() {
        assert!(role_allows(Role::Lead, Action::Share));
        assert!(!role_allows(Role::Member, Action::Publish));
        assert!(!role_allows(Role::Viewer, Action::ViewWip));
        assert!(!role_allows(Role::Lead, Action::ManageMembers));
        assert!(role_allows(Role::Admin, Action::ManageMembers));
    }
}
