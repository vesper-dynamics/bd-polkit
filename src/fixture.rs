//! A mock polkit authority on an internally started, disposable D-Bus.
use crate::{
    model::{self, Identity, Model, Outcome},
    private_bus::PrivateBus,
    protocol::{AGENT_IFACE, AGENT_PATH, Agent},
};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};
use zbus::{
    blocking::{Connection, Proxy, connection::Builder},
    fdo,
    message::Header,
    zvariant::{OwnedValue, Value},
};

const AUTHORITY_NAME: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const AUTHORITY_IFACE: &str = "org.freedesktop.PolicyKit1.Authority";

type Subject = (String, HashMap<String, OwnedValue>);
fn fixture_subject() -> Subject {
    (
        "unix-session".into(),
        HashMap::from([(
            "session-id".into(),
            OwnedValue::try_from(Value::from("bd-fixture")).expect("literal string"),
        )]),
    )
}

#[derive(Default)]
struct Registration {
    expected: String,
    registered: bool,
}
struct MockAuthority(Arc<Mutex<Registration>>);

#[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl MockAuthority {
    fn register_authentication_agent(
        &self,
        subject: Subject,
        locale: String,
        object_path: String,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| fdo::Error::Failed("Fixture registration failed".into()))?;
        if header.sender().is_none_or(|s| s.as_str() != state.expected)
            || subject != fixture_subject()
            || locale != "C"
            || object_path != AGENT_PATH
            || state.registered
        {
            return Err(fdo::Error::AccessDenied(
                "Only the fixture registration is accepted".into(),
            ));
        }
        state.registered = true;
        Ok(())
    }
    fn unregister_authentication_agent(
        &self,
        subject: Subject,
        object_path: String,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| fdo::Error::Failed("Fixture registration failed".into()))?;
        if header.sender().is_none_or(|s| s.as_str() != state.expected)
            || subject != fixture_subject()
            || object_path != AGENT_PATH
            || !state.registered
        {
            return Err(fdo::Error::AccessDenied(
                "Only the fixture registration is accepted".into(),
            ));
        }
        state.registered = false;
        Ok(())
    }
}

fn agent_proxy<'a>(authority: &'a Connection, agent: &'a str) -> zbus::Result<Proxy<'a>> {
    Proxy::new(authority, agent, AGENT_PATH, AGENT_IFACE)
}
fn identities() -> Vec<Identity> {
    [1000u32, 1001]
        .into_iter()
        .map(|uid| {
            (
                "unix-user".into(),
                HashMap::from([("uid".into(), OwnedValue::from(uid))]),
            )
        })
        .collect()
}
fn begin_call(authority: &Connection, agent: &str, cookie: &str) -> zbus::Result<()> {
    agent_proxy(authority, agent)?.call(
        "BeginAuthentication",
        &(
            model::ACTION,
            model::MESSAGE,
            "",
            HashMap::<String, String>::new(),
            cookie,
            identities(),
        ),
    )
}

pub struct Fixture {
    pub model: Model,
    authority: Connection,
    agent: Connection,
    agent_sender: String,
    sequence: AtomicU64,
    busy: Arc<AtomicBool>,
    // Declared last: disconnect both connections before stopping own daemon.
    _bus: PrivateBus,
}
impl Fixture {
    /// Spawn our own isolated daemon and register only the mock fixture subject.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_timeout(Duration::from_secs(60))
    }
    fn with_timeout(timeout: Duration) -> Result<Self, Box<dyn std::error::Error>> {
        let bus = PrivateBus::start()?;
        let registration = Arc::new(Mutex::new(Registration::default()));
        let authority = Builder::address(bus.address())?
            .method_timeout(Duration::from_secs(65))
            .name(AUTHORITY_NAME)?
            .serve_at(AUTHORITY_PATH, MockAuthority(registration.clone()))?
            .build()?;
        let authority_sender = authority
            .unique_name()
            .ok_or("Fixture authority missing sender")?
            .as_str()
            .to_string();
        let model = Model::default();
        let agent = Builder::address(bus.address())?
            .method_timeout(Duration::from_secs(3))
            .serve_at(
                AGENT_PATH,
                Agent {
                    authority_sender,
                    model: model.clone(),
                    timeout,
                },
            )?
            .build()?;
        let agent_sender = agent
            .unique_name()
            .ok_or("Fixture agent missing sender")?
            .as_str()
            .to_string();
        registration
            .lock()
            .map_err(|_| "Fixture registration lock")?
            .expected = agent_sender.clone();
        let authority_on_agent =
            Proxy::new(&agent, AUTHORITY_NAME, AUTHORITY_PATH, AUTHORITY_IFACE)?;
        authority_on_agent.call::<_, _, ()>(
            "RegisterAuthenticationAgent",
            &(fixture_subject(), "C", AGENT_PATH),
        )?;
        Ok(Self {
            model,
            authority,
            agent,
            agent_sender,
            sequence: AtomicU64::new(1),
            busy: Arc::new(AtomicBool::new(false)),
            _bus: bus,
        })
    }
    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }
    /// Send genuine BeginAuthentication from the mock authority; UI decides asynchronously.
    pub fn begin(&self) -> bool {
        if self.busy.swap(true, Ordering::AcqRel) {
            return false;
        }
        let cookie = format!("fixture-{}", self.sequence.fetch_add(1, Ordering::Relaxed));
        let authority = self.authority.clone();
        let agent = self.agent_sender.clone();
        let busy = self.busy.clone();
        if thread::Builder::new()
            .name("bd-polkit-fixture".into())
            .spawn(move || {
                // Any returned result is a fixture outcome, never permission.
                let _ = begin_call(&authority, &agent, &cookie);
                busy.store(false, Ordering::Release);
            })
            .is_err()
        {
            self.busy.store(false, Ordering::Release);
            return false;
        }
        true
    }
    /// Mock authority sends the standard cancellation signal for the active cookie.
    pub fn cancel_from_authority(&self) -> bool {
        let Some(prompt) = self.model.snapshot().prompt else {
            return false;
        };
        let authority = self.authority.clone();
        let agent = self.agent_sender.clone();
        thread::Builder::new()
            .name("bd-polkit-cancel".into())
            .spawn(move || {
                if let Ok(proxy) = agent_proxy(&authority, &agent) {
                    let _ = proxy.call::<_, _, ()>("CancelAuthentication", &(prompt.cookie,));
                }
            })
            .is_ok()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(prompt) = self.model.snapshot().prompt {
            self.model.finish(&prompt.cookie, Outcome::Cancelled);
        }
        if let Ok(proxy) = Proxy::new(&self.agent, AUTHORITY_NAME, AUTHORITY_PATH, AUTHORITY_IFACE)
        {
            let _ = proxy.call::<_, _, ()>(
                "UnregisterAuthenticationAgent",
                &(fixture_subject(), AGENT_PATH),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Prompt;
    use std::time::Instant;
    fn pending(fixture: &Fixture) -> Prompt {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(prompt) = fixture.model.snapshot().prompt {
                return prompt;
            }
            assert!(Instant::now() < deadline, "fixture prompt timed out");
            thread::sleep(Duration::from_millis(5));
        }
    }
    fn error_named(result: zbus::Result<()>, expected: &str) {
        match result.unwrap_err() {
            zbus::Error::MethodError(name, _, _) => assert_eq!(name.as_str(), expected),
            other => panic!("unexpected D-Bus error: {other}"),
        }
    }
    #[test]
    fn genuine_agent_messages_route_and_never_authorize() {
        let fixture = Fixture::new().unwrap();
        let introspection = Proxy::new(
            &fixture.authority,
            fixture.agent_sender.as_str(),
            AGENT_PATH,
            "org.freedesktop.DBus.Introspectable",
        )
        .unwrap();
        let xml: String = introspection.call("Introspect", &()).unwrap();
        assert!(xml.contains(AGENT_IFACE));
        assert!(xml.contains("BeginAuthentication"));
        assert!(xml.contains("a(sa{sv})"));
        assert!(xml.contains("CancelAuthentication"));

        let authority = fixture.authority.clone();
        let agent = fixture.agent_sender.clone();
        let begin = thread::spawn(move || begin_call(&authority, &agent, "fixture-test-one"));
        let prompt = pending(&fixture);
        let intruder = Builder::address(fixture._bus.address())
            .unwrap()
            .method_timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        // A peer on the private bus still cannot impersonate the authority.
        error_named(
            begin_call(&intruder, &fixture.agent_sender, "intruder"),
            "org.freedesktop.PolicyKit1.Error.NotAuthorized",
        );
        let intruder_proxy = agent_proxy(&intruder, &fixture.agent_sender).unwrap();
        error_named(
            intruder_proxy.call("CancelAuthentication", &("fixture-test-one",)),
            "org.freedesktop.PolicyKit1.Error.NotAuthorized",
        );
        let real_proxy = agent_proxy(&fixture.authority, &fixture.agent_sender).unwrap();
        error_named(
            begin_call(&fixture.authority, &fixture.agent_sender, "other-pending"),
            "org.freedesktop.PolicyKit1.Error.Failed",
        );
        error_named(
            real_proxy.call("CancelAuthentication", &("different-cookie",)),
            "org.freedesktop.PolicyKit1.Error.Failed",
        );
        assert!(fixture.model.acknowledge(&prompt, 1001));
        error_named(
            begin.join().unwrap(),
            "org.freedesktop.PolicyKit1.Error.Failed",
        );

        let authority = fixture.authority.clone();
        let agent = fixture.agent_sender.clone();
        let begin = thread::spawn(move || begin_call(&authority, &agent, "fixture-test-two"));
        let prompt = pending(&fixture);
        assert!(fixture.model.snapshot().outcome.is_none());
        assert!(fixture.cancel_from_authority());
        error_named(
            begin.join().unwrap(),
            "org.freedesktop.PolicyKit1.Error.Cancelled",
        );
        assert!(!fixture.model.acknowledge(&prompt, 1001));
        assert_eq!(fixture.model.snapshot().outcome, Some(Outcome::Cancelled));
    }
    #[test]
    fn expiry_finishes_real_pending_dbus_call_without_success() {
        let fixture = Fixture::with_timeout(Duration::from_millis(25)).unwrap();
        error_named(
            begin_call(
                &fixture.authority,
                &fixture.agent_sender,
                "fixture-expiration",
            ),
            "org.freedesktop.PolicyKit1.Error.Cancelled",
        );
        assert_eq!(fixture.model.snapshot().outcome, Some(Outcome::TimedOut));
        assert!(fixture.model.snapshot().prompt.is_none());
    }
}
