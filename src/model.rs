//! Bounded request state; a fixture review can never grant authorization.
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};
use zbus::zvariant::OwnedValue;

pub(crate) const ACTION: &str = "org.babydragon.fixture.review";
pub(crate) const MESSAGE: &str = "Review a synthetic settings request";
pub(crate) type Identity = (String, std::collections::HashMap<String, OwnedValue>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    AcknowledgedFixture,
    Cancelled,
    TimedOut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub action: String,
    pub message: String,
    pub identities: Vec<u32>,
    pub(crate) cookie: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub prompt: Option<Prompt>,
    pub outcome: Option<Outcome>,
}

struct Pending {
    prompt: Prompt,
    response: async_channel::Sender<Outcome>,
}
#[derive(Default)]
struct Inner {
    pending: Option<Pending>,
    outcome: Option<Outcome>,
    used_cookies: HashSet<String>,
}
#[derive(Clone, Default)]
pub struct Model(Arc<Mutex<Inner>>);

pub(crate) fn valid_cookie(cookie: &str) -> bool {
    !cookie.is_empty()
        && cookie.len() <= 96
        && cookie
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn identity_uid(value: Identity) -> Result<u32, &'static str> {
    let (kind, mut details) = value;
    if kind != "unix-user" || details.len() != 1 {
        return Err("Unsupported fixture identity");
    }
    let uid = details
        .remove("uid")
        .and_then(|v| u32::try_from(v).ok())
        .ok_or("Invalid fixture UID")?;
    if !matches!(uid, 1000 | 1001) {
        return Err("Unknown fixture identity");
    }
    Ok(uid)
}
pub(crate) fn request(
    action: String,
    message: String,
    icon: String,
    details: std::collections::HashMap<String, String>,
    cookie: String,
    identities: Vec<Identity>,
) -> Result<Prompt, &'static str> {
    // The private mock is deliberately narrow; never display arbitrary authority
    // payloads or external images as though they were trusted system requests.
    if action != ACTION
        || message != MESSAGE
        || !icon.is_empty()
        || !details.is_empty()
        || !valid_cookie(&cookie)
        || identities.is_empty()
        || identities.len() > 2
    {
        return Err("Unsupported fixture authentication request");
    }
    let identities: Vec<_> = identities
        .into_iter()
        .map(identity_uid)
        .collect::<Result<_, _>>()?;
    if identities.len() == 2 && identities[0] == identities[1] {
        return Err("Repeated fixture identity");
    }
    Ok(Prompt {
        action,
        message,
        identities,
        cookie,
    })
}
impl Model {
    pub fn snapshot(&self) -> Snapshot {
        self.0
            .lock()
            .map(|state| Snapshot {
                prompt: state.pending.as_ref().map(|p| p.prompt.clone()),
                outcome: state.outcome,
            })
            .unwrap_or_default()
    }
    pub(crate) fn begin(
        &self,
        prompt: Prompt,
    ) -> Result<async_channel::Receiver<Outcome>, &'static str> {
        let mut state = self.0.lock().map_err(|_| "Fixture unavailable")?;
        if state.pending.is_some() {
            return Err("Fixture already has a pending request");
        }
        // A cookie must never be reused, even when its prior request completed.
        // Bound the fixture's history; a new fixture creates a fresh private bus.
        if state.used_cookies.len() >= 1024 || !state.used_cookies.insert(prompt.cookie.clone()) {
            return Err("Repeated or exhausted fixture cookie");
        }
        let (response, receiver) = async_channel::bounded(1);
        state.outcome = None;
        state.pending = Some(Pending { prompt, response });
        Ok(receiver)
    }
    pub(crate) fn finish(&self, cookie: &str, outcome: Outcome) -> bool {
        let Ok(mut state) = self.0.lock() else {
            return false;
        };
        if !state
            .pending
            .as_ref()
            .is_some_and(|p| p.prompt.cookie == cookie)
        {
            return false;
        }
        let Some(pending) = state.pending.take() else {
            return false;
        };
        state.outcome = Some(outcome);
        let _ = pending.response.try_send(outcome);
        true
    }
    /// Acknowledge a displayed fixture challenge, never a real auth request.
    pub fn acknowledge(&self, prompt: &Prompt, selected: u32) -> bool {
        if !prompt.identities.contains(&selected) {
            return false;
        }
        if self.snapshot().prompt.as_ref() != Some(prompt) {
            return false;
        }
        self.finish(&prompt.cookie, Outcome::AcknowledgedFixture)
    }
    pub fn cancel(&self, prompt: &Prompt) -> bool {
        self.finish(&prompt.cookie, Outcome::Cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    fn sample(cookie: &str) -> Prompt {
        request(
            ACTION.into(),
            MESSAGE.into(),
            String::new(),
            HashMap::new(),
            cookie.into(),
            vec![(
                "unix-user".into(),
                HashMap::from([("uid".into(), OwnedValue::from(1000u32))]),
            )],
        )
        .unwrap()
    }
    #[test]
    fn request_is_single_pending_and_stale_decisions_fail() {
        let model = Model::default();
        let first = sample("fixture-one");
        let second = sample("fixture-two");
        let response = model.begin(first.clone()).unwrap();
        assert!(model.begin(second.clone()).is_err());
        assert!(!model.acknowledge(&first, 0));
        assert!(!model.cancel(&second));
        assert!(model.cancel(&first));
        assert_eq!(response.try_recv().unwrap(), Outcome::Cancelled);
        let response = model.begin(second.clone()).unwrap();
        assert!(!model.acknowledge(&first, 1000));
        assert!(model.acknowledge(&second, 1000));
        assert_eq!(response.try_recv().unwrap(), Outcome::AcknowledgedFixture);
        assert!(model.begin(first).is_err());
        assert!(model.begin(second).is_err());
    }
    #[test]
    fn unsupported_fixture_identity_and_payload_are_rejected() {
        assert!(
            request(
                "real.action".into(),
                MESSAGE.into(),
                String::new(),
                HashMap::new(),
                "cookie".into(),
                vec![]
            )
            .is_err()
        );
        assert!(!valid_cookie("cookie\n"));
        assert!(!valid_cookie(&"a".repeat(97)));
        assert!(
            identity_uid((
                "unix-user".into(),
                HashMap::from([("uid".into(), OwnedValue::from(0u32))])
            ))
            .is_err()
        );
    }
}
