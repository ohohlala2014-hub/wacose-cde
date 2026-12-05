use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::DomainError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamingField {
    pub key: String,
    pub allowed: Option<Vec<String>>,
    /// Biểu thức chính quy mà giá trị phải khớp toàn bộ.
    pub pattern: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamingScheme {
    pub fields: Vec<NamingField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentName {
    pub parts: Vec<(String, String)>,
    pub full: String,
}

fn field(key: &str, pattern: &str) -> NamingField {
    NamingField {
        key: key.into(),
        allowed: None,
        pattern: pattern.into(),
    }
}

/// Tên tiếng Việt của một trường trong tên hồ sơ.
pub fn field_label(key: &str) -> &str {
    match key {
        "project" => "Mã dự án",
        "originator" => "Đơn vị lập",
        "volume" => "Khối/hạng mục",
        "level" => "Tầng/vị trí",
        "type" => "Loại hồ sơ",
        "role" => "Bộ môn",
        "number" => "Số thứ tự",
        other => other,
    }
}

fn field_hint(key: &str, pattern: &str) -> String {
    match key {
        "project" | "originator" => "cần 3 đến 6 chữ in hoa hoặc số".into(),
        "volume" | "level" => "cần đúng 2 chữ in hoa hoặc số (dùng ZZ nếu không áp dụng)".into(),
        "type" => {
            "cần 2 chữ in hoa hoặc số, ví dụ DR (bản vẽ), M3 (mô hình), CA (tính toán)".into()
        }
        "role" => "cần 1 đến 2 chữ in hoa, ví dụ S (kết cấu), A (kiến trúc)".into(),
        "number" => "cần đúng 4 chữ số, ví dụ 0001".into(),
        _ => format!("cần khớp mẫu {pattern}"),
    }
}

impl NamingScheme {
    /// Dự án-Đơn vị-Khối-Tầng-Loại-Bộ môn-Số theo ISO 19650-2.
    pub fn iso19650_default() -> Self {
        Self {
            fields: vec![
                field("project", "^[A-Z0-9]{3,6}$"),
                field("originator", "^[A-Z0-9]{3,6}$"),
                field("volume", "^[A-Z0-9]{2}$"),
                field("level", "^[A-Z0-9]{2}$"),
                field("type", "^[A-Z0-9]{2}$"),
                field("role", "^[A-Z]{1,2}$"),
                field("number", "^[0-9]{4}$"),
            ],
        }
    }

    pub fn parse(&self, name: &str) -> Result<DocumentName, DomainError> {
        let name = name.trim();
        if !name.is_ascii() {
            return Err(DomainError::NonAscii);
        }
        let values: Vec<&str> = name.split('-').collect();
        if values.len() != self.fields.len() {
            return Err(DomainError::WrongFieldCount {
                expected: self.fields.len(),
                got: values.len(),
            });
        }
        let mut parts = Vec::with_capacity(values.len());
        for (f, v) in self.fields.iter().zip(values) {
            let re = Regex::new(&f.pattern).map_err(|e| DomainError::InvalidName {
                field: f.key.clone(),
                reason: format!("mẫu cấu hình sai: {e}"),
            })?;
            if !re.is_match(v) {
                return Err(DomainError::InvalidName {
                    field: f.key.clone(),
                    reason: format!("'{v}' không đúng, {}", field_hint(&f.key, &f.pattern)),
                });
            }
            if let Some(allowed) = &f.allowed {
                if !allowed.iter().any(|a| a == v) {
                    return Err(DomainError::InvalidName {
                        field: f.key.clone(),
                        reason: format!("'{v}' không đúng, phải là {}", allowed.join(" hoặc ")),
                    });
                }
            }
            parts.push((f.key.clone(), v.to_string()));
        }
        Ok(DocumentName {
            parts,
            full: name.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_example() {
        let n = NamingScheme::iso19650_default()
            .parse("WCS01-WAC-ZZ-02-DR-S-0101")
            .unwrap();
        assert_eq!(n.parts[4], ("type".into(), "DR".into()));
        assert_eq!(n.full, "WCS01-WAC-ZZ-02-DR-S-0101");
    }

    #[test]
    fn rejects_wrong_field_count() {
        assert_eq!(
            NamingScheme::iso19650_default().parse("WCS01-WAC-02"),
            Err(DomainError::WrongFieldCount {
                expected: 7,
                got: 3
            })
        );
    }

    #[test]
    fn rejects_vietnamese_diacritics() {
        assert_eq!(
            NamingScheme::iso19650_default().parse("WCS01-WAC-ZZ-02-DR-S-Bản"),
            Err(DomainError::NonAscii)
        );
    }

    #[test]
    fn rejects_number_not_four_digits() {
        assert!(matches!(
            NamingScheme::iso19650_default().parse("WCS01-WAC-ZZ-02-DR-S-12"),
            Err(DomainError::InvalidName { field, .. }) if field == "number"
        ));
    }

    #[test]
    fn enforces_project_code_list() {
        let mut s = NamingScheme::iso19650_default();
        s.fields[0].allowed = Some(vec!["WCS01".into()]);
        assert!(s.parse("WCS01-WAC-ZZ-02-DR-S-0101").is_ok());
        assert!(matches!(s.parse("ABC01-WAC-ZZ-02-DR-S-0101"),
            Err(DomainError::InvalidName { field, .. }) if field == "project"));
    }
}
