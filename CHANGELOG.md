# Changelog

## 1.1.0

Follows version 2.5.0 of Laposta's PHP library. All changes are additions.

- Added labels: `client.labels()` with `create`, `get`, `all`, `update` (rename, recolor, `clear_color`), `delete` and `force_delete`, and the `Label`, `NewLabel`, `UpdateLabel`, `LabelColor` and `LabelId` types.
- Added `add_label` and `remove_label` to `NewMember`, `UpdateMember` and `SyncMember`, which give or take away labels by name and keep the member's other labels. In a bulk sync, unknown label names are created.
- Added automations: `client.automations()` with `get`, `all`, `all_with_status`, `start`, `stop` and `refresh`, and the `Automation`, `AutomationStatus` and `AutomationId` types.
- Added partner API keys: `client.partner().accounts()`, `Client::with_account` and `ClientBuilder::account_id`. The account is sent as the Basic authentication password.
- Added paging and a status filter for campaigns (`campaigns().list` with `CampaignQuery` and `CampaignStatus`, and `campaigns().stream`) and paging for reports (`reports().list` with `ReportQuery`, and `reports().stream`). `all()` is unchanged.
- Added `ApiError::details` with the `details` of an error, such as where a label is still in use or why an automation could not be started.
- Added `ErrorType::InsufficientRights` and `is_forbidden()` on `Error` and `ApiError`, for a partner key without the right for a request.

## 1.0.2

- Fixed decoding of member and campaign history: the API wraps each event as `{"event": {...}}`, which resulted in empty events. Both the wrapped and the bare form are accepted now.
- Fixed `fields().all()` and `get()` failing on the email field of a list, for which the API returns `custom_name: null`. `Field::custom_name` is an empty string in that case.
- Documented that the members list only accepts `order` together with `order_by`, and fixed the `pagination` example accordingly.
- Documented the environment variables used by the examples.

## 1.0.1

- Added runnable examples for each part of the API in the `examples` directory.

## 1.0.0

First stable release. The API follows semantic versioning; see the stability policy in the README.

- Breaking: `Error::Http` now holds the new `HttpError` instead of `reqwest::Error`. It offers `is_timeout()` and `is_connect()`; the original error is available through `source()`.
- Documented the stability policy in the README.

## 0.2.1

Avoid cloning large response bodies when decoding, which mainly benefits bulk member sync and history requests.

## 0.2.0

Update minimum Rust version to 1.88

## 0.1.1

No changes to the library. First release published through Trusted Publishing.

## 0.1.0

Initial release.
