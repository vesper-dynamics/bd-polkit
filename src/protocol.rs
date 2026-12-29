//! The standard polkit AuthenticationAgent D-Bus method signatures on the private bus.
use crate::model::{self, Identity, Model, Outcome};
use std::{collections::HashMap, time::Duration};
use zbus::{DBusError, message::Header};

pub(crate) const AGENT_PATH: &str = "/org/babydragon/AuthenticationAgent";
pub(crate) const AGENT_IFACE: &str = "org.freedesktop.PolicyKit1.AuthenticationAgent";

#[derive(Debug, DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
pub(crate) enum AuthError {
    Failed(String),
    Cancelled(String),
    NotAuthorized(String),
    #[zbus(error)]
    ZBus(zbus::Error),
}

pub(crate) struct Agent {
    pub(crate) authority_sender: String,
    pub(crate) model: Model,
    pub(crate) timeout: Duration,
}

impl Agent {
    fn authorize(&self, header: &Header<'_>) -> Result<(), AuthError> {
        if header
            .sender()
            .is_some_and(|s| s.as_str() == self.authority_sender)
        {
            Ok(())
        } else {
            Err(AuthError::NotAuthorized(
                "Only private fixture authority allowed".into(),
            ))
        }
    }
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    // Standard signature: sss a{ss} s a(sa{sv}) -> ()
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        icon_name: String,
        details: HashMap<String, String>,
        cookie: String,
        identities: Vec<Identity>,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), AuthError> {
        self.authorize(&header)?;
        let prompt = model::request(
            action_id,
            message,
            icon_name,
            details,
            cookie.clone(),
            identities,
        )
        .map_err(|e| AuthError::Failed(e.into()))?;
        let receiver = self
            .model
            .begin(prompt)
            .map_err(|e| AuthError::Failed(e.into()))?;
        let outcome = futures_lite::future::race(
            async { receiver.recv().await.unwrap_or(Outcome::Cancelled) },
            async {
                async_io::Timer::after(self.timeout).await;
                // If another completion won just before the deadline, the
                // receiver carries that decision instead.
                if self.model.finish(&cookie, Outcome::TimedOut) {
                    Outcome::TimedOut
                } else {
                    receiver.recv().await.unwrap_or(Outcome::Cancelled)
                }
            },
        )
        .await;
        // No auth helper, no Authority.AuthenticationAgentResponse call and
        // never success, including explicit acknowledgement of the fixture.
        match outcome {
            Outcome::AcknowledgedFixture => Err(AuthError::Failed(
                "Fixture acknowledged; no authentication performed".into(),
            )),
            Outcome::Cancelled | Outcome::TimedOut => {
                Err(AuthError::Cancelled("Fixture cancelled".into()))
            }
        }
    }

    async fn cancel_authentication(
        &self,
        cookie: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), AuthError> {
        self.authorize(&header)?;
        if !model::valid_cookie(&cookie) || !self.model.finish(&cookie, Outcome::Cancelled) {
            return Err(AuthError::Failed("No matching pending fixture".into()));
        }
        Ok(())
    }
}
