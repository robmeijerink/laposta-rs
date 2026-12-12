//! Automations: listing, starting, stopping and activating changes.

use std::fmt;

use reqwest::Method;
use serde::Deserialize;
use serde_json::Value;

use crate::client::{Body, Client, Query, decode, decode_list};
use crate::error::{Error, Result};
use crate::serde_util::u64_or_string;
use crate::types::{AccountId, AutomationId};

/// Status of an automation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AutomationStatus {
    /// Running. Also when it has changes that have not been activated yet.
    Active,
    /// Paused or never started.
    Inactive,
    /// A status this crate does not know about. Rejected as a filter.
    #[default]
    #[serde(other)]
    Unknown,
}

impl fmt::Display for AutomationStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
            Self::Unknown => "unknown",
        })
    }
}

/// An automation.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Automation {
    /// Owning account.
    pub account_id: AccountId,
    /// Automation id.
    pub automation_id: AutomationId,
    /// Name.
    pub name: String,
    /// Status.
    pub status: AutomationStatus,
    /// Number of times members started the automation.
    #[serde(deserialize_with = "u64_or_string")]
    pub started: u64,
    /// Account timezone used for the datetime fields.
    pub timezone: String,
    /// Creation time.
    pub created: String,
    /// Creation time in ISO 8601 format.
    pub created_iso: String,
    /// Time of the last modification.
    pub modified: Option<String>,
    /// Time of the last modification in ISO 8601 format.
    pub modified_iso: Option<String>,
    /// Warning returned by [`Automations::start`] or [`Automations::refresh`],
    /// for example when the automation can start itself again.
    pub warning: Option<String>,
}

fn decode_automation(mut response: Value) -> Result<Automation> {
    let warning = match response.get_mut("warning").map(Value::take) {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text),
        Some(other) => Some(other.to_string()),
    };
    if let (Some(warning), Some(Value::Object(automation))) =
        (warning, response.get_mut("automation"))
    {
        automation
            .entry("warning")
            .or_insert(Value::String(warning));
    }
    decode(response, "automation")
}

/// Operations on automations, obtained from [`Client::automations`].
#[derive(Debug, Clone, Copy)]
pub struct Automations<'a> {
    client: &'a Client,
}

impl<'a> Automations<'a> {
    pub(crate) fn new(client: &'a Client) -> Self {
        Self { client }
    }

    /// Fetches an automation.
    pub async fn get(&self, automation_id: &AutomationId) -> Result<Automation> {
        let response = self
            .client
            .send(
                Method::GET,
                &["automation", automation_id.as_str()],
                &Query::new(),
                Body::None,
            )
            .await?;
        decode_automation(response)
    }

    /// Fetches all automations of the account. Deleted automations are left out.
    pub async fn all(&self) -> Result<Vec<Automation>> {
        self.list(Query::new()).await
    }

    /// Fetches the automations with the given status.
    pub async fn all_with_status(&self, status: AutomationStatus) -> Result<Vec<Automation>> {
        if status == AutomationStatus::Unknown {
            return Err(Error::InvalidInput(
                "AutomationStatus::Unknown cannot be used as a filter".into(),
            ));
        }
        self.list(Query::new().with("status", status)).await
    }

    async fn list(&self, query: Query) -> Result<Vec<Automation>> {
        let response = self
            .client
            .send(Method::GET, &["automation"], &query, Body::None)
            .await?;
        decode_list(response, "automation")
    }

    /// Starts an inactive automation, like the Activate button in the application.
    ///
    /// When the check fails, the automation stays inactive and the error's
    /// [`details`](crate::ApiError::details) lists the problems.
    pub async fn start(&self, automation_id: &AutomationId) -> Result<Automation> {
        self.action(automation_id, "start").await
    }

    /// Pauses an active automation. Members already in it continue where they
    /// were when it is started again.
    pub async fn stop(&self, automation_id: &AutomationId) -> Result<Automation> {
        self.action(automation_id, "stop").await
    }

    /// Activates the changes made to an active automation, like the Activate
    /// changes button in the application.
    ///
    /// When the check fails, the previous version keeps running and the
    /// error's [`details`](crate::ApiError::details) lists the problems.
    pub async fn refresh(&self, automation_id: &AutomationId) -> Result<Automation> {
        self.action(automation_id, "refresh").await
    }

    async fn action(&self, automation_id: &AutomationId, action: &str) -> Result<Automation> {
        let response = self
            .client
            .send(
                Method::POST,
                &["automation", automation_id.as_str(), "action", action],
                &Query::new(),
                Body::None,
            )
            .await?;
        decode_automation(response)
    }
}
