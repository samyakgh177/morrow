use uuid::Uuid;

/// Abstraction for generating stable entity identifiers.
pub trait IdGenerator: Send + Sync {
    fn next_id(&self) -> Uuid;
}
