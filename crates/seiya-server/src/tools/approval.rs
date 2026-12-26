//! One-shot in-memory approvals. No execution or permission inheritance.
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use uuid::Uuid;

const LIFETIME: Duration = Duration::from_secs(120);
const MAX_PENDING: usize = 32;
const MAX_ARGUMENT_BYTES: usize = 128 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Operation {
    /// Opaque server-owned identifiers, never client-supplied paths.
    pub(crate) session: Uuid,
    pub(crate) project: Uuid,
    pub(crate) tool: &'static str,
    pub(crate) arguments: Value,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Denied {
    Invalid,
    Full,
    NotApproved,
    Unavailable,
}

struct Entry {
    operation: Operation,
    expires: Instant,
}

#[derive(Default)]
pub(crate) struct Approvals(Mutex<BTreeMap<Uuid, Entry>>);

impl Approvals {
    /// Call only after an authenticated, explicit user confirmation of the
    /// exact server-held proposal. Creating a proposal is not an approval.
    pub(crate) fn approve(&self, operation: Operation, now: Instant) -> Result<Uuid, Denied> {
        if operation.session.is_nil()
            || operation.project.is_nil()
            || operation.tool.is_empty()
            || !operation.arguments.is_object()
            || serde_json::to_vec(&operation.arguments)
                .map_err(|_| Denied::Invalid)?
                .len()
                > MAX_ARGUMENT_BYTES
        {
            return Err(Denied::Invalid);
        }
        let expires = now.checked_add(LIFETIME).ok_or(Denied::Unavailable)?;
        let mut entries = self.0.lock().map_err(|_| Denied::Unavailable)?;
        entries.retain(|_, entry| now < entry.expires);
        if entries.len() >= MAX_PENDING {
            return Err(Denied::Full);
        }
        let id = Uuid::new_v4();
        if entries.contains_key(&id) {
            return Err(Denied::Unavailable);
        }
        entries.insert(id, Entry { operation, expires });
        Ok(id)
    }

    /// Called by the host just before dispatch. Mismatch never grants access;
    /// a failed or uncertain executor must require a new explicit approval.
    pub(crate) fn consume(
        &self,
        id: Uuid,
        requested: &Operation,
        now: Instant,
    ) -> Result<(), Denied> {
        let mut entries = self.0.lock().map_err(|_| Denied::Unavailable)?;
        entries.retain(|_, entry| now < entry.expires);
        if !entries
            .get(&id)
            .is_some_and(|entry| &entry.operation == requested)
        {
            return Err(Denied::NotApproved);
        }
        entries.remove(&id);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn cancel_session(&self, session: Uuid) -> Result<(), Denied> {
        self.0
            .lock()
            .map_err(|_| Denied::Unavailable)?
            .retain(|_, entry| entry.operation.session != session);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn operation() -> Operation {
        Operation {
            session: Uuid::new_v4(),
            project: Uuid::new_v4(),
            tool: "fixture",
            arguments: json!({"file":"notes.md","text":"exact bytes"}),
        }
    }

    #[test]
    fn approval_is_scoped_exact_and_single_use() {
        let table = Approvals::default();
        let original = operation();
        let now = Instant::now();
        assert_eq!(
            table.consume(Uuid::new_v4(), &original, now),
            Err(Denied::NotApproved)
        );
        let id = table.approve(original.clone(), now).unwrap();
        for different in [
            Operation {
                project: Uuid::new_v4(),
                ..original.clone()
            },
            Operation {
                session: Uuid::new_v4(),
                ..original.clone()
            },
            Operation {
                tool: "other",
                ..original.clone()
            },
            Operation {
                arguments: json!({"file":"notes.md","text":"changed"}),
                ..original.clone()
            },
        ] {
            assert_eq!(table.consume(id, &different, now), Err(Denied::NotApproved));
        }
        assert_eq!(table.consume(id, &original, now), Ok(()));
        assert_eq!(table.consume(id, &original, now), Err(Denied::NotApproved));
    }

    #[test]
    fn approval_expires_and_cancellation_does_not_cross_sessions() {
        let table = Approvals::default();
        let original = operation();
        let other = operation();
        let now = Instant::now();
        let expired = table.approve(original.clone(), now).unwrap();
        assert_eq!(
            table.consume(expired, &original, now + LIFETIME),
            Err(Denied::NotApproved)
        );
        let own = table.approve(original.clone(), now).unwrap();
        let theirs = table.approve(other.clone(), now).unwrap();
        table.cancel_session(original.session).unwrap();
        assert_eq!(table.consume(own, &original, now), Err(Denied::NotApproved));
        assert_eq!(table.consume(theirs, &other, now), Ok(()));
    }

    #[test]
    fn simultaneous_confirmed_dispatches_cannot_both_consume_approval() {
        let table = Approvals::default();
        let original = operation();
        let now = Instant::now();
        let id = table.approve(original.clone(), now).unwrap();
        let outcomes = std::thread::scope(|scope| {
            let first = scope.spawn(|| table.consume(id, &original, now));
            let second = scope.spawn(|| table.consume(id, &original, now));
            [first.join().unwrap(), second.join().unwrap()]
        });
        assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
        assert!(outcomes.contains(&Err(Denied::NotApproved)));
    }

    #[test]
    fn approval_pool_bounds_memory_and_recovers_expired_capacity() {
        let table = Approvals::default();
        let now = Instant::now();
        assert_eq!(
            table.approve(
                Operation {
                    arguments: json!({"text":"x".repeat(MAX_ARGUMENT_BYTES)}),
                    ..operation()
                },
                now
            ),
            Err(Denied::Invalid)
        );
        for _ in 0..MAX_PENDING {
            assert!(table.approve(operation(), now).is_ok());
        }
        assert_eq!(table.approve(operation(), now), Err(Denied::Full));
        assert!(table.approve(operation(), now + LIFETIME).is_ok());
    }
}
