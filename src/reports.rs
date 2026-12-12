//! Campaign results.

use futures_util::stream::BoxStream;
use reqwest::Method;
use serde::Deserialize;

use crate::client::{Body, Client, Query, decode, decode_list};
use crate::error::Result;
use crate::pagination::{self, Page, decode_page};
use crate::serde_util::{f64_or_string, u64_or_string};
use crate::types::{AccountId, CampaignId, Cursor, Limit};

/// Results of a sent campaign.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Report {
    /// Owning account.
    pub account_id: AccountId,
    /// Campaign id.
    pub campaign_id: CampaignId,
    /// Emails sent.
    #[serde(deserialize_with = "u64_or_string")]
    pub sent: u64,
    /// Emails accepted by the receiving server.
    #[serde(deserialize_with = "u64_or_string")]
    pub accepted: u64,
    /// Addresses removed from the list.
    #[serde(deserialize_with = "u64_or_string")]
    pub cleaned: u64,
    /// Spam complaints.
    #[serde(deserialize_with = "u64_or_string")]
    pub complained: u64,
    /// Hard bounces.
    #[serde(deserialize_with = "u64_or_string")]
    pub hardbounced: u64,
    /// Unsubscriptions.
    #[serde(deserialize_with = "u64_or_string")]
    pub unsubscribed: u64,
    /// Members that opened the email at least once.
    #[serde(deserialize_with = "u64_or_string")]
    pub opened_unique: u64,
    /// Members that clicked at least once.
    #[serde(deserialize_with = "u64_or_string")]
    pub clicked_unique: u64,
    /// Members that requested the web version.
    #[serde(deserialize_with = "u64_or_string")]
    pub webversion_unique: u64,
    /// Accepted emails as a fraction of sent emails.
    #[serde(deserialize_with = "f64_or_string")]
    pub accepted_ratio: f64,
    /// Opened emails as a fraction of accepted emails.
    #[serde(deserialize_with = "f64_or_string")]
    pub opened_ratio: f64,
    /// Clicked emails as a fraction of accepted emails.
    #[serde(deserialize_with = "f64_or_string")]
    pub clicked_ratio: f64,
}

/// Paging for listing reports.
///
/// Without a [`limit`](Self::limit) or [`cursor`](Self::cursor) the API
/// returns every report in one response.
#[derive(Debug, Clone, Default)]
pub struct ReportQuery {
    limit: Option<Limit>,
    cursor: Option<Cursor>,
}

impl ReportQuery {
    /// Creates a query.
    pub fn new() -> Self {
        Self::default()
    }

    /// Page size. Enables paging.
    pub fn limit(mut self, limit: Limit) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Continues after the given cursor. Enables paging.
    pub fn cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = Some(cursor);
        self
    }

    fn to_query(&self) -> Query {
        Query::new()
            .with_opt("limit", self.limit)
            .with_opt("cursor", self.cursor.as_ref())
    }
}

/// Campaign reports, obtained from [`Client::reports`].
#[derive(Debug, Clone, Copy)]
pub struct Reports<'a> {
    client: &'a Client,
}

impl<'a> Reports<'a> {
    pub(crate) fn new(client: &'a Client) -> Self {
        Self { client }
    }

    /// Fetches the report of a campaign.
    pub async fn get(&self, campaign_id: &CampaignId) -> Result<Report> {
        let response = self
            .client
            .send(
                Method::GET,
                &["report", campaign_id.as_str()],
                &Query::new(),
                Body::None,
            )
            .await?;
        decode(response, "report")
    }

    /// Fetches the reports of all campaigns.
    pub async fn all(&self) -> Result<Vec<Report>> {
        let response = self
            .client
            .send(Method::GET, &["report"], &Query::new(), Body::None)
            .await?;
        decode_list(response, "report")
    }

    /// Fetches one page of reports, or all of them when the query does not enable paging.
    pub async fn list(&self, query: &ReportQuery) -> Result<Page<Report>> {
        let response = self
            .client
            .send(Method::GET, &["report"], &query.to_query(), Body::None)
            .await?;
        decode_page(response, "report")
    }

    /// Streams all reports, fetching pages of up to 1000 as needed.
    pub fn stream(&self, query: ReportQuery) -> BoxStream<'static, Result<Report>> {
        let client = self.client.clone();
        pagination::items(move |cursor| {
            let client = client.clone();
            let mut query = query.clone();
            query.cursor = cursor;
            query.limit.get_or_insert_with(Limit::default);
            async move { Reports::new(&client).list(&query).await }
        })
    }
}
