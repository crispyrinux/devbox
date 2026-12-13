use serde::{Deserialize, Serialize};
use ulid::Ulid;
use uuid::Uuid;

use crate::error::AppError;

const DEFAULT_ID_COUNT: usize = 5;
const MAX_ID_COUNT: usize = 100;
const DEFAULT_NANOID_LEN: usize = 21;
const MIN_NANOID_LEN: usize = 4;
const MAX_NANOID_LEN: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdKind {
    UuidV4,
    UuidV7,
    Ulid,
    NanoId,
}

#[derive(Debug, Deserialize)]
pub struct GenerateIdsRequest {
    pub kind: IdKind,
    pub count: Option<usize>,
    pub length: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct GenerateIdsResponse {
    pub kind: IdKind,
    pub count: usize,
    pub ids: Vec<String>,
}

pub fn generate_ids(req: &GenerateIdsRequest) -> Result<GenerateIdsResponse, AppError> {
    let count = req.count.unwrap_or(DEFAULT_ID_COUNT);
    if !(1..=MAX_ID_COUNT).contains(&count) {
        return Err(AppError::Validation(format!(
            "Count must be between 1 and {MAX_ID_COUNT}."
        )));
    }

    let length = req.length.unwrap_or(DEFAULT_NANOID_LEN);
    if req.kind == IdKind::NanoId && !(MIN_NANOID_LEN..=MAX_NANOID_LEN).contains(&length) {
        return Err(AppError::Validation(format!(
            "NanoID length must be between {MIN_NANOID_LEN} and {MAX_NANOID_LEN}."
        )));
    }

    let mut ids = Vec::with_capacity(count);
    for _ in 0..count {
        let value = match req.kind {
            IdKind::UuidV4 => Uuid::new_v4().to_string(),
            IdKind::UuidV7 => Uuid::now_v7().to_string(),
            IdKind::Ulid => Ulid::new().to_string(),
            IdKind::NanoId => nanoid::nanoid!(length),
        };
        ids.push(value);
    }

    Ok(GenerateIdsResponse {
        kind: req.kind,
        count,
        ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_uuid_ulid_and_nanoid() {
        let v4 = generate_ids(&GenerateIdsRequest {
            kind: IdKind::UuidV4,
            count: Some(2),
            length: None,
        })
        .expect("uuid v4");
        assert_eq!(v4.ids.len(), 2);
        assert_eq!(
            Uuid::parse_str(&v4.ids[0])
                .expect("valid uuid")
                .get_version_num(),
            4
        );

        let v7 = generate_ids(&GenerateIdsRequest {
            kind: IdKind::UuidV7,
            count: Some(1),
            length: None,
        })
        .expect("uuid v7");
        assert_eq!(
            Uuid::parse_str(&v7.ids[0])
                .expect("valid uuid")
                .get_version_num(),
            7
        );

        let ulids = generate_ids(&GenerateIdsRequest {
            kind: IdKind::Ulid,
            count: Some(1),
            length: None,
        })
        .expect("ulid");
        assert_eq!(ulids.ids[0].len(), 26);

        let nano = generate_ids(&GenerateIdsRequest {
            kind: IdKind::NanoId,
            count: Some(3),
            length: Some(12),
        })
        .expect("nanoid");
        assert_eq!(nano.ids.len(), 3);
        assert_eq!(nano.ids[0].len(), 12);
    }

    #[test]
    fn rejects_out_of_range_count_and_nanoid_length() {
        let count_err = generate_ids(&GenerateIdsRequest {
            kind: IdKind::UuidV4,
            count: Some(101),
            length: None,
        })
        .expect_err("count too large");
        assert!(matches!(count_err, AppError::Validation(_)));

        let len_err = generate_ids(&GenerateIdsRequest {
            kind: IdKind::NanoId,
            count: Some(1),
            length: Some(2),
        })
        .expect_err("length too small");
        assert!(matches!(len_err, AppError::Validation(_)));
    }
}
