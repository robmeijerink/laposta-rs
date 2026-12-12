//! Labels of a list.
//!
//! Members get or lose labels through [`NewMember::add_label`](crate::NewMember::add_label),
//! [`UpdateMember::add_label`](crate::UpdateMember::add_label) and their `remove_label`
//! counterparts.

use std::fmt;

use reqwest::Method;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::client::{Body, Client, Query, decode, decode_list, to_value, with_field};
use crate::error::{Error, Result};
use crate::serde_util::u64_or_string;
use crate::types::{LabelId, ListId};

const MAX_NAME_CHARS: usize = 40;

/// Color of a label in the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum LabelColor {
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Teal.
    Teal,
    /// Blue.
    Blue,
    /// Violet.
    Violet,
    /// Purple.
    Purple,
    /// Pink.
    Pink,
    /// Brown.
    Brown,
    /// A color this crate does not know about. Rejected when sent.
    #[serde(other)]
    Unknown,
}

impl LabelColor {
    fn as_str(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Teal => "teal",
            Self::Blue => "blue",
            Self::Violet => "violet",
            Self::Purple => "purple",
            Self::Pink => "pink",
            Self::Brown => "brown",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for LabelColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for LabelColor {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

/// Member counts of a label.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct LabelMembers {
    /// Active members that have this label.
    #[serde(deserialize_with = "u64_or_string")]
    pub active: u64,
}

/// A label of a list.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Label {
    /// Label id.
    pub label_id: LabelId,
    /// The list the label belongs to.
    pub list_id: ListId,
    /// Name, unique within the list regardless of case.
    pub name: String,
    /// Color in the application, if any.
    pub color: Option<LabelColor>,
    /// Member counts.
    pub members: LabelMembers,
    /// Account timezone used for the datetime fields.
    pub timezone: String,
    /// Creation time.
    pub created: String,
    /// Creation time in ISO 8601 format.
    pub created_iso: String,
    /// `active`, or `deleted` in the response to a delete.
    pub state: String,
    /// Whether [`Labels::create`] brought back a label that was deleted before,
    /// with the members it had.
    pub restored: bool,
}

/// Parameters for creating a label.
#[derive(Debug, Clone, Serialize)]
pub struct NewLabel {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<LabelColor>,
}

impl NewLabel {
    /// Creates a label with a name of at most 40 characters.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            color: None,
        }
    }

    /// Gives the label a color. Without one the label has no color.
    pub fn color(mut self, color: LabelColor) -> Self {
        self.color = Some(color);
        self
    }
}

/// Parameters for updating a label. Only fields that are set are changed.
#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateLabel {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_color_change"
    )]
    color: Option<Option<LabelColor>>,
}

fn serialize_color_change<S: Serializer>(
    color: &Option<Option<LabelColor>>,
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    match color {
        Some(Some(color)) => color.serialize(s),
        _ => s.serialize_str(""),
    }
}

impl UpdateLabel {
    /// Creates an update that changes nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Renames the label. Members, segments, campaigns and automations keep it.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Changes the color.
    pub fn color(mut self, color: LabelColor) -> Self {
        self.color = Some(Some(color));
        self
    }

    /// Removes the color.
    pub fn clear_color(mut self) -> Self {
        self.color = Some(None);
        self
    }
}

fn validate_name(name: &str) -> Result<()> {
    let chars = name.trim().chars().count();
    if chars == 0 {
        return Err(Error::InvalidInput("a label name cannot be empty".into()));
    }
    if chars > MAX_NAME_CHARS {
        return Err(Error::InvalidInput(format!(
            "a label name is limited to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(())
}

fn validate_color(color: Option<LabelColor>) -> Result<()> {
    if color == Some(LabelColor::Unknown) {
        return Err(Error::InvalidInput(
            "LabelColor::Unknown cannot be sent".into(),
        ));
    }
    Ok(())
}

fn decode_label(mut response: Value) -> Result<Label> {
    let restored = response.get("restored").and_then(Value::as_bool) == Some(true);
    if let (true, Some(Value::Object(label))) = (restored, response.get_mut("label")) {
        label.insert("restored".to_owned(), Value::Bool(true));
    }
    decode(response, "label")
}

/// Operations on labels, obtained from [`Client::labels`].
#[derive(Debug, Clone, Copy)]
pub struct Labels<'a> {
    client: &'a Client,
}

impl<'a> Labels<'a> {
    pub(crate) fn new(client: &'a Client) -> Self {
        Self { client }
    }

    /// Creates a label in a list.
    ///
    /// When the list already has a label with this name (regardless of case),
    /// that label is returned unchanged and the color is not applied, so this
    /// is safe to repeat. A name of a deleted label brings that label back;
    /// [`Label::restored`] is then `true`.
    pub async fn create(&self, list_id: &ListId, label: &NewLabel) -> Result<Label> {
        validate_name(&label.name)?;
        validate_color(label.color)?;
        let body = Body::Form(with_field(to_value(label)?, "list_id", list_id.as_str()));
        let response = self
            .client
            .send(Method::POST, &["label"], &Query::new(), body)
            .await?;
        decode_label(response)
    }

    /// Fetches a label.
    pub async fn get(&self, list_id: &ListId, label_id: LabelId) -> Result<Label> {
        let query = Query::new().with("list_id", list_id);
        let response = self
            .client
            .send(
                Method::GET,
                &["label", &label_id.to_string()],
                &query,
                Body::None,
            )
            .await?;
        decode_label(response)
    }

    /// Fetches all labels of a list (at most 1000), in the order of the labels field.
    pub async fn all(&self, list_id: &ListId) -> Result<Vec<Label>> {
        let query = Query::new().with("list_id", list_id);
        let response = self
            .client
            .send(Method::GET, &["label"], &query, Body::None)
            .await?;
        decode_list(response, "label")
    }

    /// Renames or recolors a label.
    pub async fn update(
        &self,
        list_id: &ListId,
        label_id: LabelId,
        update: &UpdateLabel,
    ) -> Result<Label> {
        if update.name.is_none() && update.color.is_none() {
            return Err(Error::InvalidInput(
                "a label update needs a name or a color".into(),
            ));
        }
        if let Some(name) = &update.name {
            validate_name(name)?;
        }
        validate_color(update.color.flatten())?;
        let body = Body::Form(with_field(to_value(update)?, "list_id", list_id.as_str()));
        let response = self
            .client
            .send(
                Method::POST,
                &["label", &label_id.to_string()],
                &Query::new(),
                body,
            )
            .await?;
        decode_label(response)
    }

    /// Deletes a label. Its members stay, without the label.
    ///
    /// A label that is still used in a segment, campaign selection or
    /// automation is not deleted: the API answers with code 999 and
    /// [`ApiError::details`](crate::ApiError::details) lists where it is used.
    /// Use [`force_delete`](Self::force_delete) to delete it anyway.
    pub async fn delete(&self, list_id: &ListId, label_id: LabelId) -> Result<Label> {
        self.delete_with(list_id, label_id, false).await
    }

    /// Deletes a label even when it is still in use. Conditions on the label
    /// in segments, campaigns and automations then match no members.
    pub async fn force_delete(&self, list_id: &ListId, label_id: LabelId) -> Result<Label> {
        self.delete_with(list_id, label_id, true).await
    }

    async fn delete_with(&self, list_id: &ListId, label_id: LabelId, force: bool) -> Result<Label> {
        let query = Query::new()
            .with("list_id", list_id)
            .with_opt("force", force.then_some("true"));
        let response = self
            .client
            .send(
                Method::DELETE,
                &["label", &label_id.to_string()],
                &query,
                Body::None,
            )
            .await?;
        decode_label(response)
    }
}
