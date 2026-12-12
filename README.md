# laposta-rs

Async Rust client for the [Laposta](https://laposta.nl) email marketing API (v2).

> This is an unofficial, community-maintained library. It is not affiliated with, endorsed by or supported by Laposta.

It covers lists, fields, segments, labels, members, campaigns, automations, reports and webhooks, including bulk member sync, cursor based paging and partner API keys. See the [Laposta API documentation](https://api.laposta.nl/doc/index.en.php) for the underlying endpoints.

```toml
[dependencies]
laposta-rs = "1.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## Usage

```rust
use std::net::Ipv4Addr;

use laposta_rs::{Client, Email, ListId, NewMember};

#[tokio::main]
async fn main() -> laposta_rs::Result<()> {
    let client = Client::new(std::env::var("LAPOSTA_API_KEY").unwrap());
    let list_id = ListId::new("BaImMu3JZA");

    let member = client
        .members()
        .create(
            &list_id,
            &NewMember::new(Email::parse("rob@example.net")?, Ipv4Addr::new(198, 51, 100, 10))
                .custom_field("name", "Rob")
                .upsert(true),
        )
        .await?;

    println!("{} is {:?}", member.email, member.state);
    Ok(())
}
```

The IP address is the one the subscriber signed up from; the API requires it.

Find your API key in Laposta under *Access & Subscription* → *Links - API*.

### Types instead of strings

List, member and campaign ids are distinct types, so passing a campaign id where a list id is expected does not compile. `Email`, `Timestamp` and `Limit` are validated when you construct them; `std::net::IpAddr` and `url::Url` are used where the API expects an address or URL. Members can be addressed by id or email through `MemberRef`.

Fields that only make sense together are modelled that way: `NewFieldKind::SelectSingle` carries its options, `NewCampaign::new` needs at least one audience, and `SyncMembers::new` needs at least one action.

### Paginating

`members().list` returns a single `Page`. To walk through everything, use the stream variants, which follow the cursors for you:

```rust
use futures::TryStreamExt;
use laposta_rs::MemberQuery;

let mut members = client.members().stream(&list_id, MemberQuery::new());
while let Some(member) = members.try_next().await? {
    println!("{}", member.email);
}
```

The same works for `campaigns().stream`, `reports().stream`, `members().history_stream` and `campaigns().history_stream`. `CampaignQuery` can also filter on draft or sent campaigns.

### Labels

Labels belong to a list and are managed through `client.labels()`. Members get or lose labels by name, keeping their other labels:

```rust
use laposta_rs::{LabelColor, NewLabel, UpdateMember};

client.labels().create(&list_id, &NewLabel::new("Customer").color(LabelColor::Green)).await?;
client
    .members()
    .update(&list_id, &member_id, &UpdateMember::new().add_label("Customer").remove_label("Lead"))
    .await?;
```

A label that is still used in a segment, campaign or automation is only deleted with `force_delete`; `delete` fails with code 999 and the error's `details` say where the label is used.

### Partner API keys

A partner key works in every account of a partner environment. List the accounts, then make requests in one of them with `with_account`, which shares the connection pool:

```rust
let partner = Client::new(partner_key);
let accounts = partner.partner().accounts().await?;
let client = partner.with_account(accounts[0].account_id.clone());
let lists = client.lists().all().await?;
```

`ClientBuilder::account_id` sets the account up front. A key without the right for a request gets a 403, which `Error::is_forbidden` recognises.

### Errors

Failed requests return `Error::Api` with the HTTP status, error type, code, offending parameter and, for some errors, `details`:

```rust
match client.lists().get(&list_id).await {
    Err(e) if e.is_not_found() => println!("no such list"),
    Err(e) => return Err(e),
    Ok(list) => println!("{}", list.name),
}
```

### Rate limiting

Laposta allows 30 requests per minute on free and 120 on paid accounts. Retrying after an HTTP 429 is opt-in:

```rust
let client = Client::builder().api_key(key).max_retries(3).build()?;
```

The client then waits for the `Retry-After` duration (at most 60 seconds) before each retry.

### Timeouts and redirects

Requests time out after 60 seconds (10 seconds to connect); change it with `Client::builder().timeout(..)`. Large bulk syncs may need more. The default HTTP client does not follow redirects, since the API never redirects. If you pass your own `reqwest::Client`, its settings apply as is.

The base URL must use `https`. Plain `http` is only accepted for loopback addresses, which is useful for mock servers.

### Webhooks

With the `webhook` feature (on by default) you can verify and parse incoming notifications:

```rust
use laposta_rs::webhooks::{parse_payload, verify_signature};

if verify_signature(body, signature_header, webhook.secret.as_ref().unwrap().expose()) {
    let payload = parse_payload(body)?;
}
```

A signature does not protect against replays; compare `payload.date_requested` with the current time if that matters.

## Examples

The `examples` directory has a runnable example per part of the API:

| Example | Shows |
|---|---|
| `quickstart` | Fetch a list and stream its active members |
| `client_config` | Retries and timeouts |
| `lists`, `fields`, `segments` | Managing lists, fields and segments |
| `members`, `bulk_sync` | Adding, updating and bulk syncing members |
| `labels` | Managing labels and giving them to members |
| `pagination` | Paging by hand and with streams |
| `campaigns`, `reports` | Creating, testing and reporting on campaigns |
| `automations` | Listing, stopping and starting automations |
| `partner` | Working in the accounts of a partner environment |
| `webhooks`, `webhook_receiver` | Registering webhooks and verifying incoming requests |
| `errors` | Handling the different kinds of errors |

They are configured through environment variables:

| Variable | Needed by | |
|---|---|---|
| `LAPOSTA_API_KEY` | all examples except `partner` and `webhook_receiver` | Your API key |
| `LAPOSTA_LIST_ID` | all examples except `automations`, `client_config`, `errors`, `lists`, `partner`, `reports` and `webhook_receiver` | The id of an existing list to work in |
| `LAPOSTA_SENDER_EMAIL` | `campaigns` | An approved sender address; the example sends a test mail to it |
| `LAPOSTA_PARTNER_KEY` | `partner` | A partner API key |

Run one with your credentials, for example:

```sh
LAPOSTA_API_KEY=... LAPOSTA_LIST_ID=... cargo run --example members
```

The examples do not read a `.env` file. To use one, export it first: `set -a; . ./.env; set +a`.

The examples that create something remove it again, but they do talk to the real API, so try them on a throwaway list first. `bulk_sync` additionally needs bulk requests to be enabled for your account.

## Stability

This crate follows semantic versioning, with these exceptions:

- `ClientBuilder::http_client` accepts a `reqwest::Client`. Moving to a new reqwest major version is released as a minor version of this crate.
- Raising the minimum supported Rust version is also released as a minor version.
- Enums and structs marked `#[non_exhaustive]` may gain variants and fields in minor versions.

Transport errors are wrapped in `HttpError`, so reqwest's error type is not part of the public API.

## Features

| Feature | Default | |
|---|---|---|
| `rustls-tls` | yes | TLS through rustls |
| `native-tls` | no | TLS through the platform library |
| `webhook` | yes | Signature verification and payload types |

Use `default-features = false, features = ["native-tls"]` to switch TLS backends.

## Testing

```sh
cargo test
```

The unit and integration tests run against a mock server. To exercise the real API with a throwaway list:

```sh
LAPOSTA_API_KEY=... cargo test --test live -- --ignored
```

They create their own lists and delete them again, only read campaigns, reports and automations, and skip the bulk sync step when bulk requests are not enabled for your account. The live tests also read a `.env` file in the project root: copy `.env.example` to `.env` and fill it in. Variables that are already set in your environment win over the file. The crate itself never reads `.env`.

## License

MIT

---

This library is developed by [Solvalutions](https://solvalutions.nl) and [Rob Meijerink](https://robmeijerink.nl).

*&copy;&nbsp;2026 &mdash; Built by Rob Meijerink.*
