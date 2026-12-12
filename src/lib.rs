//! Async client for the [Laposta](https://laposta.nl) email marketing API.
//!
//! ```no_run
//! use std::net::Ipv4Addr;
//!
//! use laposta_rs::{Client, Email, ListId, NewMember};
//!
//! # async fn run() -> laposta_rs::Result<()> {
//! let client = Client::new("your-api-key");
//! let list_id = ListId::new("BaImMu3JZA");
//!
//! let member = NewMember::new(Email::parse("rob@example.net")?, Ipv4Addr::new(198, 51, 100, 10))
//!     .custom_field("name", "Rob");
//! let member = client.members().create(&list_id, &member).await?;
//! println!("added {}", member.member_id);
//! # Ok(())
//! # }
//! ```
//!
//! Identifiers, email addresses, timestamps and page sizes are separate types
//! that are checked when you construct them, so a malformed value never
//! reaches the network.
//!
//! # Features
//!
//! - `rustls-tls` (default): TLS through rustls.
//! - `native-tls`: TLS through the platform library.
//! - `webhook` (default): signature verification and payload types for
//!   incoming webhooks.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod client;
mod error;
mod form;
mod serde_util;

pub mod automations;
pub mod campaigns;
pub mod fields;
pub mod history;
pub mod labels;
pub mod lists;
pub mod members;
pub mod pagination;
pub mod partner;
pub mod reports;
pub mod segments;
pub mod types;
pub mod webhooks;

pub use client::{Client, ClientBuilder};
pub use error::{ApiError, Error, ErrorCode, ErrorType, HttpError, Result};
pub use pagination::{Page, Pagination};
pub use types::{
    AccountId, AutomationId, CampaignId, Cursor, Email, FieldId, LabelId, Limit, ListId, MemberId,
    MemberRef, SegmentId, SortOrder, Timestamp, WebhookId,
};

pub use automations::{Automation, AutomationStatus};
pub use campaigns::{
    Audience, Campaign, CampaignContent, CampaignQuery, CampaignStatus, NewCampaign, Sender,
    UpdateCampaign,
};
pub use fields::{Field, NewField, NewFieldKind, UpdateField};
pub use history::{Event, History, HistoryQuery};
pub use labels::{Label, LabelColor, NewLabel, UpdateLabel};
pub use lists::{List, NewList, SyncAction, SyncMember, SyncMembers, UpdateList};
pub use members::{
    Member, MemberFilterState, MemberQuery, MemberState, NewMember, UpdateMember,
    WritableMemberState,
};
pub use partner::PartnerAccount;
pub use reports::{Report, ReportQuery};
pub use segments::{NewSegment, Segment, UpdateSegment};
pub use webhooks::{NewWebhook, UpdateWebhook, Webhook, WebhookEvent};
