//! Validated multi-host edgeX V2 REST (`edgex-prod-v2`, `spot`) and WebSocket v1
//! (`/api/v1/{public,private}/ws`) endpoint configuration built on
//! `tidecurl_utils::ValidatedEndpoint`.

use std::string::String;

use edgecurl_types::{AccountId, TimestampMs, Utf8Bytes};
use tidecurl_utils::{QueryBuilder, ValidatedEndpoint, utf8_from_string};
use vitrina::View;

use crate::{
  error::{EndpointConfigError, EndpointUrlField},
  network::{EndpointHost, Environment},
};

fn validate_rest(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_http_base(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

fn validate_ws(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_ws(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

/// Optional per-host URL overrides used to construct [`Endpoints`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(attrs(inline)))]
pub struct EndpointOptions {
  /// Target edgeX V2 environment supplying canonical defaults.
  #[view(get(const), with(attrs(inline)))]
  environment: Environment,
  /// Optional override for the Perps V2 REST base URL (`https://edgex-prod-v2.edgex.exchange`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  perps_rest_url: Option<String>,
  /// Optional override for the Unified Asset / Spot REST base URL (`https://spot.edgex.exchange`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  spot_rest_url: Option<String>,
  /// Optional override for the Public WebSocket URL (`/api/v1/public/ws`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  public_ws_url: Option<String>,
  /// Optional override for the Private WebSocket base URL (`/api/v1/private/ws`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  private_ws_url: Option<String>,
}

impl Default for EndpointOptions {
  #[inline]
  fn default() -> Self {
    Self::official(Environment::Mainnet)
  }
}

impl EndpointOptions {
  /// Creates options targeting canonical edgeX V2 URLs for `environment`.
  #[inline]
  pub const fn official(environment: Environment) -> Self {
    Self {
      environment,
      perps_rest_url: None,
      spot_rest_url: None,
      public_ws_url: None,
      private_ws_url: None,
    }
  }

  /// Validates all overrides and constructs resolved [`Endpoints`].
  #[inline]
  pub fn resolve(&self) -> Result<Endpoints, EndpointConfigError> {
    Endpoints::from_options(self)
  }
}

/// Validated multi-host URLs for edgeX V2 Perps REST, Spot/Unified Asset REST, Public WS
/// (`/api/v1/public/ws`), and Private WS (`/api/v1/private/ws`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Endpoints {
  environment: Environment,
  perps_rest: ValidatedEndpoint,
  spot_rest: ValidatedEndpoint,
  public_ws: ValidatedEndpoint,
  private_ws: ValidatedEndpoint,
}

impl Endpoints {
  /// Returns canonical edgeX V2 mainnet endpoints across all four logical hosts.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Returns canonical edgeX V2 endpoints for `environment`.
  pub fn for_environment(environment: Environment) -> Self {
    Self {
      environment,
      perps_rest: ValidatedEndpoint::parse_http_base(environment.perps_rest_url())
        .expect("canonical edgeX Perps REST URL is valid"),
      spot_rest: ValidatedEndpoint::parse_http_base(environment.spot_rest_url())
        .expect("canonical edgeX Spot REST URL is valid"),
      public_ws: ValidatedEndpoint::parse_ws(environment.public_ws_url())
        .expect("canonical edgeX Public WS URL is valid"),
      private_ws: ValidatedEndpoint::parse_ws(environment.private_ws_url())
        .expect("canonical edgeX Private WS URL is valid"),
    }
  }

  /// Validates and constructs [`Endpoints`] from [`EndpointOptions`].
  pub fn from_options(options: &EndpointOptions) -> Result<Self, EndpointConfigError> {
    let env = options.environment();
    let perps_rest = match options.perps_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::PerpsRest, url)?,
      None => validate_rest(EndpointUrlField::PerpsRest, env.perps_rest_url())?,
    };
    let spot_rest = match options.spot_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::SpotRest, url)?,
      None => validate_rest(EndpointUrlField::SpotRest, env.spot_rest_url())?,
    };
    let public_ws = match options.public_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::PublicWs, url)?,
      None => validate_ws(EndpointUrlField::PublicWs, env.public_ws_url())?,
    };
    let private_ws = match options.private_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::PrivateWs, url)?,
      None => validate_ws(EndpointUrlField::PrivateWs, env.private_ws_url())?,
    };
    Ok(Self {
      environment: env,
      perps_rest,
      spot_rest,
      public_ws,
      private_ws,
    })
  }

  /// Returns the target [`Environment`].
  #[inline]
  pub const fn environment(&self) -> Environment {
    self.environment
  }

  /// Returns the validated endpoint for `host`.
  #[inline]
  pub const fn endpoint_for(&self, host: EndpointHost) -> &ValidatedEndpoint {
    match host {
      EndpointHost::PerpsRest => &self.perps_rest,
      EndpointHost::SpotRest => &self.spot_rest,
      EndpointHost::PublicWs => &self.public_ws,
      EndpointHost::PrivateWs => &self.private_ws,
    }
  }

  /// Returns the normalized base URL string for `host`.
  #[inline]
  pub fn base_url_for(&self, host: EndpointHost) -> &str {
    self.endpoint_for(host).as_str()
  }

  /// Joins the validated base URL for `host` with a relative `path_and_query`.
  #[inline]
  pub fn resolve_rest_url(&self, host: EndpointHost, path_and_query: &str) -> Utf8Bytes {
    self.endpoint_for(host).join_path_and_query(path_and_query)
  }

  /// Returns the Public WebSocket dial URL (`/api/v1/public/ws`).
  #[inline]
  pub fn public_ws_url(&self) -> &str {
    self.public_ws.as_str()
  }

  /// Builds the authenticated Private WebSocket upgrade URL
  /// (`.../api/v1/private/ws?accountId=<id>&timestamp=<ms>`), ready to pair with the four
  /// `X-edgeX-*` HMAC headers produced by `build_private_ws_sign_request`.
  pub fn private_ws_connect_url(&self, account_id: AccountId, timestamp: TimestampMs) -> Utf8Bytes {
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", account_id.get());
    query.push_i64("timestamp", timestamp.as_millis());
    utf8_from_string(query.finish(self.private_ws.as_str()))
  }
}

impl Default for Endpoints {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}
