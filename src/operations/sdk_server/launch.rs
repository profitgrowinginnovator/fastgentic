//! Local-only handoff from the managed demo launcher to independent webchat tabs.
//! The browser receives a single-use ticket, never an invitation or operator token.
use super::*;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    time::{Duration, Instant},
};

type TicketHash = [u8; 32];
type Lease = (String, Instant);
#[derive(Default)]
pub(super) struct Launches {
    pending: RefCell<BTreeMap<TicketHash, Lease>>,
    renewals: RefCell<BTreeMap<TicketHash, Lease>>,
}

fn random() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(hex::encode(bytes))
}
pub(super) fn digest(secret: &str) -> TicketHash {
    Sha256::digest(format!("Bearer {secret}")).into()
}

impl Launches {
    pub(super) fn create(
        &self,
        participants: &[super::super::demo::Participant],
    ) -> Result<BTreeMap<String, String>> {
        let mut tickets = BTreeMap::new();
        let expires = Instant::now() + Duration::from_secs(60);
        for person in participants {
            let secret = random()?;
            self.pending
                .borrow_mut()
                .insert(digest(&secret), (person.name.clone(), expires));
            tickets.insert(person.name.clone(), secret);
        }
        Ok(tickets)
    }
    pub(super) fn revoke(&self, hash: &TicketHash) {
        self.renewals.borrow_mut().remove(hash);
    }
    pub(super) fn actor(&self, hash: &TicketHash) -> Option<String> {
        self.pending
            .borrow()
            .get(hash)
            .cloned()
            .or_else(|| self.renewals.borrow().get(hash).cloned())
            .filter(|(_, until)| Instant::now() < *until)
            .map(|(actor, _)| actor)
    }
    // Consume after body validation. A second concurrent redemption must fail.
    pub(super) fn exchange(&self, hash: &TicketHash, actor: &str) -> Result<Option<String>> {
        let now = Instant::now();
        let lease = if let Some((owner, expiry)) = self.pending.borrow_mut().remove(hash) {
            if now >= expiry {
                return Ok(None);
            }
            Some((owner, now + Duration::from_secs(4 * 3600)))
        } else {
            self.renewals.borrow_mut().remove(hash)
        };
        let Some((owner, until)) = lease else {
            return Ok(None);
        };
        if owner != actor || now >= until {
            return Ok(None);
        }
        let next = random()?;
        self.renewals
            .borrow_mut()
            .insert(digest(&next), (owner, until));
        Ok(Some(next))
    }
}

#[test]
fn launch_tickets_expire_rotate_and_are_not_interchangeable() {
    let set = Launches::default();
    let ticket = digest("ticket");
    set.pending.borrow_mut().insert(
        ticket,
        ("a".into(), Instant::now() + Duration::from_secs(3)),
    );
    assert_eq!(set.actor(&ticket).as_deref(), Some("a"));
    let key = set.exchange(&ticket, "a").unwrap().unwrap();
    assert!(set.exchange(&ticket, "a").unwrap().is_none());
    assert!(set.actor(&ticket).is_none());
    assert!(set.exchange(&digest(&key), "b").unwrap().is_none());
    set.pending
        .borrow_mut()
        .insert(ticket, ("a".into(), Instant::now()));
    assert!(set.actor(&ticket).is_none());
    assert!(set.exchange(&ticket, "a").unwrap().is_none());
}
