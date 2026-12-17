//! edgeX V2 HTTP rate-limit header parser and deterministic sliding-window budget built on
//! `tidecurl_utils::SlidingWindowBudget`.

use core::time::Duration;

use tidecurl_utils::parse_retry_after_secs;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{SlidingWindowBudget, SlidingWindowConfig};
use vitrina::View;

use crate::network::RETRY_AFTER_HEADER;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::{DEFAULT_RATE_LIMIT_WINDOW_MS, DEFAULT_REST_WEIGHT_LIMIT};

/// Parsed HTTP rate-limit headers returned by edgeX V2 gateway responses.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, get(const, attrs(inline)))]
pub struct RateLimitHeaders {
  /// Optional maximum weight per window (`x-ratelimit-limit`).
  limit: Option<u32>,
  /// Optional remaining weight in the current window (`x-ratelimit-remaining`).
  remaining: Option<u32>,
  /// Optional window reset timestamp or duration (`x-ratelimit-reset`).
  reset: Option<u64>,
  /// Optional retry-after backoff duration emitted on HTTP `429` responses.
  retry_after: Option<Duration>,
}

impl RateLimitHeaders {
  /// Parses rate-limit headers from any `(name, value)` iterator using ASCII case-insensitive
  /// header name matching.
  pub fn parse<I, K, V>(headers: I) -> Self
  where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
  {
    let mut out = Self::default();
    for (name, value) in headers {
      let key = name.as_ref();
      let val = value.as_ref().trim();
      if key.eq_ignore_ascii_case("x-ratelimit-limit") {
        out.limit = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case("x-ratelimit-remaining") {
        out.remaining = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case("x-ratelimit-reset") {
        out.reset = val.parse::<u64>().ok();
      } else if key.eq_ignore_ascii_case(RETRY_AFTER_HEADER) {
        out.retry_after = parse_retry_after_secs(val);
      }
    }
    out
  }
}

/// Deterministic sliding-window REST weight budget for edgeX V2.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitBudget {
  inner: SlidingWindowBudget,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl RateLimitBudget {
  /// Creates a [`RateLimitBudget`] with a custom [`SlidingWindowConfig`].
  #[inline]
  pub const fn new(config: SlidingWindowConfig) -> Self {
    Self {
      inner: SlidingWindowBudget::new(config),
    }
  }

  /// Creates the default conservative REST rate-limit budget (`1_200` weight / 60 s).
  #[inline]
  pub const fn default_rest() -> Self {
    Self::new(SlidingWindowConfig::new(
      DEFAULT_REST_WEIGHT_LIMIT,
      DEFAULT_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Returns the active [`SlidingWindowConfig`].
  #[inline]
  pub const fn config(&self) -> SlidingWindowConfig {
    self.inner.config()
  }

  /// Returns total consumed weight in the active window at `now_ms`.
  #[inline]
  pub fn used(&mut self, now_ms: u64) -> u32 {
    self.inner.used(now_ms)
  }

  /// Returns remaining available weight at `now_ms`.
  #[inline]
  pub fn remaining(&mut self, now_ms: u64) -> u32 {
    self.inner.remaining(now_ms)
  }

  /// Returns `true` if `weight` can be acquired immediately at `now_ms`.
  #[inline]
  pub fn can_acquire(&mut self, now_ms: u64, weight: u32) -> bool {
    self.inner.can_acquire(now_ms, weight)
  }

  /// Returns `None` if `weight` is immediately available at `now_ms`, or `Some(wait)` otherwise.
  #[inline]
  pub fn retry_after(&mut self, now_ms: u64, weight: u32) -> Option<Duration> {
    self.inner.retry_after(now_ms, weight)
  }

  /// Attempts to consume `weight` at `now_ms`.
  #[inline]
  pub fn try_acquire(&mut self, now_ms: u64, weight: u32) -> Result<(), Duration> {
    self.inner.try_acquire(now_ms, weight)
  }

  /// Reconciles local budget state with server-reported [`RateLimitHeaders`] at `now_ms`.
  pub fn sync_from_headers(&mut self, now_ms: u64, headers: &RateLimitHeaders) {
    if let Some(limit) = headers.limit()
      && limit > 0
    {
      self.inner.set_max_weight(limit);
    }
    if let Some(retry) = headers.retry_after() {
      self.inner.block_for_secs(now_ms, retry.as_secs());
    }
    if let Some(remaining) = headers.remaining() {
      let reset_epoch_ms = headers.reset().map(|r| {
        if r >= 1_000_000_000_000 {
          r
        } else if r >= 1_000_000_000 {
          r.saturating_mul(1_000)
        } else {
          now_ms.saturating_add(r.saturating_mul(1_000))
        }
      });
      self
        .inner
        .reconcile_server_remaining(now_ms, remaining, reset_epoch_ms);
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Default for RateLimitBudget {
  #[inline]
  fn default() -> Self {
    Self::default_rest()
  }
}
