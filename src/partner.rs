//! Partner API keys: one key for all accounts of a partner environment.
//!
//! List the accounts with [`Partner::accounts`], then choose the account to
//! work in with [`Client::with_account`] or
//! [`ClientBuilder::account_id`](crate::ClientBuilder::account_id).

use reqwest::Method;
use serde::Deserialize;

use crate::client::{Body, Client, Query, decode_list};
use crate::error::Result;
use crate::types::AccountId;

/// An account of a partner environment.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct PartnerAccount {
    /// Account id, to pass to [`Client::with_account`].
    pub account_id: AccountId,
    /// Name of the account.
    pub name: String,
    /// Creation time.
    pub created: String,
    /// Creation time in ISO 8601 format.
    pub created_iso: String,
    /// Whether the account is blocked. Requests in it then fail with a 401.
    pub blocked: bool,
    /// Whether the API is blocked for the account. Requests in it then fail with a 401.
    pub blocked_api: bool,
}

/// Partner operations, obtained from [`Client::partner`].
#[derive(Debug, Clone, Copy)]
pub struct Partner<'a> {
    client: &'a Client,
}

impl<'a> Partner<'a> {
    pub(crate) fn new(client: &'a Client) -> Self {
        Self { client }
    }

    /// Fetches the accounts of the partner environment. Deleted accounts are
    /// left out; blocked accounts are included.
    ///
    /// Needs a partner key with the right to list the accounts. This request
    /// is always made without an account, also on a client created with
    /// [`Client::with_account`]. The API allows it 30 times per minute, so
    /// store the result instead of fetching it before every request.
    pub async fn accounts(&self) -> Result<Vec<PartnerAccount>> {
        let response = self
            .client
            .send_without_account(
                Method::GET,
                &["partner", "accounts"],
                &Query::new(),
                Body::None,
            )
            .await?;
        decode_list(response, "account")
    }
}
