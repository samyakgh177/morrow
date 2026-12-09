use uuid::Uuid;

use crate::domain::id::IdGenerator;

/// Generates time-ordered UUIDv7 identifiers in Rust.
#[derive(Debug, Default, Clone, Copy)]
pub struct UuidV7Generator;

impl IdGenerator for UuidV7Generator {
    fn next_id(&self) -> Uuid {
        Uuid::now_v7()
    }
}
