use std::fmt;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;

/// Result type used throughout the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Errors returned by the client.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The API answered with a non-success status.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// The request could not be sent or the response could not be read.
    #[error("http error: {0}")]
    Http(#[from] HttpError),
    /// The response body did not have the expected shape.
    #[error("failed to decode response: {source}")]
    Decode {
        /// Underlying deserialization error.
        source: serde_json::Error,
        /// The (possibly truncated) response body. It may contain personal data, so
        /// think twice before logging it.
        body: String,
    },
    /// The request was rejected before it was sent.
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

impl Error {
    /// Returns the API error, if this is one.
    pub fn as_api(&self) -> Option<&ApiError> {
        match self {
            Error::Api(e) => Some(e),
            _ => None,
        }
    }

    /// Whether the API reported that the requested object or URL does not exist.
    pub fn is_not_found(&self) -> bool {
        self.as_api().is_some_and(ApiError::is_not_found)
    }

    /// Whether the request was rejected because of rate limiting.
    pub fn is_rate_limited(&self) -> bool {
        self.as_api().is_some_and(ApiError::is_rate_limited)
    }

    /// Whether the API key was missing or invalid.
    pub fn is_unauthorized(&self) -> bool {
        self.as_api().is_some_and(ApiError::is_unauthorized)
    }

    /// Whether the key is valid but may not make this request, for example a
    /// partner key without the right for it.
    pub fn is_forbidden(&self) -> bool {
        self.as_api().is_some_and(ApiError::is_forbidden)
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Error::Http(HttpError(e))
    }
}

impl From<std::net::AddrParseError> for Error {
    fn from(e: std::net::AddrParseError) -> Self {
        Error::InvalidInput(e.to_string())
    }
}

/// A transport level failure: the request could not be sent or the response
/// could not be read.
///
/// This wraps the underlying HTTP library's error so that its version does not
/// become part of this crate's public API. The original error is available
/// through [`std::error::Error::source`].
#[derive(Debug)]
pub struct HttpError(reqwest::Error);

impl HttpError {
    /// Whether the request timed out.
    pub fn is_timeout(&self) -> bool {
        self.0.is_timeout()
    }

    /// Whether the connection could not be established.
    pub fn is_connect(&self) -> bool {
        self.0.is_connect()
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for HttpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// An error response from the Laposta API.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ApiError {
    /// HTTP status code.
    pub status: u16,
    /// Error category reported by the API.
    pub kind: ErrorType,
    /// Human readable message.
    pub message: String,
    /// Numeric error code, when the API supplies one.
    pub code: Option<ErrorCode>,
    /// Name of the offending request parameter, when known.
    pub parameter: Option<String>,
    /// Extra information, as sent by the API. For example where a label is
    /// still in use (an object with `segments`, `campaigns` and `automations`),
    /// or why an automation could not be started (an array of problems).
    pub details: Option<Value>,
    /// Value of the `Retry-After` header, when present.
    pub retry_after: Option<Duration>,
}

impl ApiError {
    pub(crate) fn from_response(status: u16, body: &[u8], retry_after: Option<Duration>) -> Self {
        #[derive(Deserialize)]
        struct Envelope {
            error: Raw,
        }
        #[derive(Deserialize)]
        struct Raw {
            #[serde(rename = "type")]
            kind: Option<String>,
            message: Option<String>,
            code: Option<u16>,
            parameter: Option<String>,
            details: Option<Value>,
        }

        match serde_json::from_slice::<Envelope>(body) {
            Ok(Envelope { error }) => Self {
                status,
                kind: error
                    .kind
                    .as_deref()
                    .map_or(ErrorType::Unknown, ErrorType::from_name),
                message: error.message.unwrap_or_default(),
                code: error.code.map(ErrorCode::from),
                parameter: error.parameter,
                details: error.details.filter(|d| !d.is_null()),
                retry_after,
            },
            Err(_) => Self {
                status,
                kind: ErrorType::Unknown,
                message: String::from_utf8_lossy(body).chars().take(500).collect(),
                code: None,
                parameter: None,
                details: None,
                retry_after,
            },
        }
    }

    /// Whether the API reported that the requested object or URL does not exist.
    pub fn is_not_found(&self) -> bool {
        self.status == 404 || self.code == Some(ErrorCode::UnknownObject)
    }

    /// Whether the request was rejected because of rate limiting.
    pub fn is_rate_limited(&self) -> bool {
        self.status == 429
    }

    /// Whether the API key was missing or invalid. With a partner key this
    /// also covers an unknown, blocked or missing account.
    pub fn is_unauthorized(&self) -> bool {
        self.status == 401
    }

    /// Whether the key is valid but may not make this request, for example a
    /// partner key without the right for it.
    pub fn is_forbidden(&self) -> bool {
        self.status == 403
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "laposta api error (status {}", self.status)?;
        if let Some(code) = self.code {
            write!(f, ", code {}", u16::from(code))?;
        }
        if let Some(parameter) = &self.parameter {
            write!(f, ", parameter {parameter}")?;
        }
        write!(f, "): {}", self.message)
    }
}

impl std::error::Error for ApiError {}

/// Category of an API error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorType {
    /// The URL or the way the API was invoked is wrong.
    InvalidRequest,
    /// The supplied data is wrong.
    InvalidInput,
    /// Something went wrong on the Laposta side.
    Internal,
    /// Missing or unrecognised type.
    Unknown,
    // New variants go after `Unknown`, so that its discriminant stays the same.
    /// The key may not make this request, for example a partner key without the right for it.
    InsufficientRights,
}

impl<'de> Deserialize<'de> for ErrorType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Option::<String>::deserialize(d)
            .map(|name| name.as_deref().map_or(Self::Unknown, Self::from_name))
    }
}

impl ErrorType {
    fn from_name(name: &str) -> Self {
        match name {
            "invalid_request" => Self::InvalidRequest,
            "invalid_input" => Self::InvalidInput,
            "internal" => Self::Internal,
            "insufficient_rights" => Self::InsufficientRights,
            _ => Self::Unknown,
        }
    }
}

/// Numeric error codes documented by the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorCode {
    /// 201: a parameter is empty.
    ParameterEmpty,
    /// 202: a parameter has an incorrect syntax.
    InvalidSyntax,
    /// 203: unknown parameter or object.
    UnknownObject,
    /// 204: the object already exists.
    AlreadyExists,
    /// 205: not a number.
    NotANumber,
    /// 206: not a boolean.
    NotABoolean,
    /// 207: not a date.
    NotADate,
    /// 208: not an email address.
    NotAnEmail,
    /// 209: not a URL.
    NotAUrl,
    /// 210: not valid JSON.
    NotJson,
    /// 211: rejected by the spam check.
    SpamRejected,
    /// 212: address blocked because it was cleaned earlier.
    BlockedCleaned,
    /// 213: address blocked because it unsubscribed earlier and its data was removed.
    BlockedUnsubscribed,
    /// 214: the processor agreement has not been signed.
    ProcessorAgreementMissing,
    /// 215: a parameter is too long.
    TooLong,
    /// 999: other error in a parameter.
    Other,
    /// A code this crate does not know about.
    Unrecognized(u16),
}

impl From<u16> for ErrorCode {
    fn from(code: u16) -> Self {
        match code {
            201 => Self::ParameterEmpty,
            202 => Self::InvalidSyntax,
            203 => Self::UnknownObject,
            204 => Self::AlreadyExists,
            205 => Self::NotANumber,
            206 => Self::NotABoolean,
            207 => Self::NotADate,
            208 => Self::NotAnEmail,
            209 => Self::NotAUrl,
            210 => Self::NotJson,
            211 => Self::SpamRejected,
            212 => Self::BlockedCleaned,
            213 => Self::BlockedUnsubscribed,
            214 => Self::ProcessorAgreementMissing,
            215 => Self::TooLong,
            999 => Self::Other,
            other => Self::Unrecognized(other),
        }
    }
}

impl From<ErrorCode> for u16 {
    fn from(code: ErrorCode) -> Self {
        match code {
            ErrorCode::ParameterEmpty => 201,
            ErrorCode::InvalidSyntax => 202,
            ErrorCode::UnknownObject => 203,
            ErrorCode::AlreadyExists => 204,
            ErrorCode::NotANumber => 205,
            ErrorCode::NotABoolean => 206,
            ErrorCode::NotADate => 207,
            ErrorCode::NotAnEmail => 208,
            ErrorCode::NotAUrl => 209,
            ErrorCode::NotJson => 210,
            ErrorCode::SpamRejected => 211,
            ErrorCode::BlockedCleaned => 212,
            ErrorCode::BlockedUnsubscribed => 213,
            ErrorCode::ProcessorAgreementMissing => 214,
            ErrorCode::TooLong => 215,
            ErrorCode::Other => 999,
            ErrorCode::Unrecognized(other) => other,
        }
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        u16::deserialize(d).map(Self::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_error_envelope() {
        let body = br#"{"error":{"type":"invalid_input","message":"Invalid email","code":208,"parameter":"email"}}"#;
        let err = ApiError::from_response(400, body, None);
        assert_eq!(err.kind, ErrorType::InvalidInput);
        assert_eq!(err.code, Some(ErrorCode::NotAnEmail));
        assert_eq!(err.parameter.as_deref(), Some("email"));
        assert_eq!(err.message, "Invalid email");
        assert_eq!(
            err.to_string(),
            "laposta api error (status 400, code 208, parameter email): Invalid email"
        );
    }

    #[test]
    fn keeps_error_details() {
        let body = br#"{"error":{"type":"invalid_input","message":"Label is in use","parameter":"label_id","code":999,"details":{"segments":[{"segment_id":"pDrp5KOD0z","name":"Utrecht"}],"campaigns":[],"automations":[]}}}"#;
        let err = ApiError::from_response(400, body, None);
        assert_eq!(err.code, Some(ErrorCode::Other));
        let details = err.details.expect("details");
        assert_eq!(details["segments"][0]["segment_id"], "pDrp5KOD0z");

        let body = br#"{"error":{"type":"invalid_request","message":"No valid API-key provided"}}"#;
        assert!(ApiError::from_response(401, body, None).details.is_none());
    }

    #[test]
    fn error_type_deserializes_unknown_names_and_null() {
        let kinds: Vec<ErrorType> = serde_json::from_str(
            r#"["invalid_input", "insufficient_rights", "something_new", null]"#,
        )
        .unwrap();
        assert_eq!(
            kinds,
            [
                ErrorType::InvalidInput,
                ErrorType::InsufficientRights,
                ErrorType::Unknown,
                ErrorType::Unknown
            ]
        );
    }

    #[test]
    fn insufficient_rights_is_forbidden() {
        let body = br#"{"error":{"type":"insufficient_rights","message":"This partner key does not have the right for this call (list_create)"}}"#;
        let err = ApiError::from_response(403, body, None);
        assert_eq!(err.kind, ErrorType::InsufficientRights);
        assert!(Error::from(err).is_forbidden());
    }

    #[test]
    fn falls_back_to_raw_body() {
        let err = ApiError::from_response(502, b"<html>Bad gateway</html>", None);
        assert_eq!(err.kind, ErrorType::Unknown);
        assert_eq!(err.message, "<html>Bad gateway</html>");
    }

    #[test]
    fn unknown_object_counts_as_not_found() {
        let body = br#"{"error":{"type":"invalid_input","message":"Unknown list","code":203}}"#;
        assert!(ApiError::from_response(400, body, None).is_not_found());
    }

    #[test]
    fn unparsable_ip_address_converts_with_question_mark() {
        fn parse(s: &str) -> Result<std::net::IpAddr> {
            Ok(s.parse()?)
        }
        assert!(parse("198.51.100.10").is_ok());
        assert!(matches!(parse("999.1.1.1"), Err(Error::InvalidInput(_))));
    }

    #[test]
    fn code_round_trips() {
        for n in [201, 208, 214, 215, 999, 777] {
            assert_eq!(u16::from(ErrorCode::from(n)), n);
        }
    }
}
