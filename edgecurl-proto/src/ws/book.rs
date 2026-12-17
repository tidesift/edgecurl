//! Deterministic edgeX V2 L2 order book state built on `tidecurl_utils::L2Book` with `SNAPSHOT`
//! and incremental `CHANGED` delta application and version continuity tracking.

use std::vec::Vec;

use edgecurl_types::{ContractId, Decimal, DepthType, rest::quote::OrderBook};
use tidecurl_utils::L2Book;
use vitrina::View;

/// Outcome of applying an edgeX V2 [`OrderBook`] snapshot or incremental diff onto [`L2BookState`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum BookApplyOutcome {
  /// Full `SNAPSHOT` replaced the local order book and established a fresh version baseline.
  AppliedSnapshot,
  /// Incremental `CHANGED` delta updated price levels (zero sizes removed) and advanced version.
  AppliedDelta,
  /// Update carried an older or already-applied `end_version` and was ignored.
  IgnoredStale,
  /// Update belonged to a different contract ID and was ignored.
  IgnoredOther,
  /// Incremental update arrived before a snapshot or with a version gap; caller should resync via
  /// `GetDepth` or re-subscribing.
  NeedsResync,
}

/// Deterministic local L2 order book state for a single edgeX V2 [`ContractId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L2BookState {
  contract_id: ContractId,
  book: L2Book<Decimal, Decimal>,
  last_version: Option<u64>,
  synced: bool,
}

impl L2BookState {
  /// Creates an empty unsynchronized [`L2BookState`] for `contract_id`.
  #[inline]
  pub const fn new(contract_id: ContractId) -> Self {
    Self {
      contract_id,
      book: L2Book::new(),
      last_version: None,
      synced: false,
    }
  }

  /// Returns the target [`ContractId`] tracked by this book.
  #[inline]
  pub const fn contract_id(&self) -> ContractId {
    self.contract_id
  }

  /// Returns a shared reference to the underlying [`L2Book`].
  #[inline]
  pub const fn book(&self) -> &L2Book<Decimal, Decimal> {
    &self.book
  }

  /// Returns `true` if a baseline snapshot has been applied without an unresolved gap.
  #[inline]
  pub const fn is_synced(&self) -> bool {
    self.synced
  }

  /// Returns the last applied `end_version`, if present on received book frames.
  #[inline]
  pub const fn last_version(&self) -> Option<u64> {
    self.last_version
  }

  /// Clears all book levels and resets synchronization state.
  #[inline]
  pub fn clear(&mut self) {
    self.book.clear();
    self.last_version = None;
    self.synced = false;
  }

  /// Applies a REST `getDepth` snapshot or WebSocket `depth.{contractId}.{15|200}` update
  /// (`DepthType::Snapshot` or `DepthType::Changed`).
  pub fn apply_order_book(&mut self, update: &OrderBook) -> BookApplyOutcome {
    if update.contract_id() != self.contract_id {
      return BookApplyOutcome::IgnoredOther;
    }

    match update.depth_type() {
      DepthType::Snapshot => {
        if let (Some(prev), Some(end)) = (self.last_version, update.end_version())
          && end < prev
        {
          return BookApplyOutcome::IgnoredStale;
        }
        self.book.replace_snapshot(
          update.bids().iter().map(|lvl| (lvl.price(), lvl.size())),
          update.asks().iter().map(|lvl| (lvl.price(), lvl.size())),
          Decimal::is_positive,
        );
        self.last_version = update.end_version().or(update.start_version());
        self.synced = true;
        BookApplyOutcome::AppliedSnapshot
      }
      DepthType::Changed => {
        if !self.synced {
          return BookApplyOutcome::NeedsResync;
        }
        if let Some(prev) = self.last_version {
          if let Some(end) = update.end_version()
            && end <= prev
          {
            return BookApplyOutcome::IgnoredStale;
          }
          if let Some(start) = update.start_version()
            && start > prev.saturating_add(1)
          {
            self.synced = false;
            return BookApplyOutcome::NeedsResync;
          }
        }
        self.book.apply_deltas(
          update.bids().iter().map(|lvl| (lvl.price(), lvl.size())),
          update.asks().iter().map(|lvl| (lvl.price(), lvl.size())),
          Decimal::is_positive,
        );
        if let Some(end) = update.end_version() {
          self.last_version = Some(end);
        }
        BookApplyOutcome::AppliedDelta
      }
      DepthType::Unknown => BookApplyOutcome::NeedsResync,
    }
  }

  /// Returns the best bid `(price, size)`, if any.
  #[inline]
  pub fn best_bid(&self) -> Option<(Decimal, Decimal)> {
    self.book.best_bid().map(|(&p, &s)| (p, s))
  }

  /// Returns the best ask `(price, size)`, if any.
  #[inline]
  pub fn best_ask(&self) -> Option<(Decimal, Decimal)> {
    self.book.best_ask().map(|(&p, &s)| (p, s))
  }

  /// Returns the exact arithmetic mid price `(best_bid + best_ask) / 2`, if both sides exist.
  #[inline]
  pub fn mid_price(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    bid.checked_add(ask)?.checked_div(Decimal::from(2_u32))
  }

  /// Returns the top-of-book spread `best_ask - best_bid`, if both sides exist.
  #[inline]
  pub fn spread(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    ask.checked_sub(bid)
  }

  /// Returns up to `depth` best bid levels ordered highest-to-lowest price.
  pub fn top_bids(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    self
      .book
      .bids_desc()
      .take(depth)
      .map(|(&p, &s)| (p, s))
      .collect()
  }

  /// Returns up to `depth` best ask levels ordered lowest-to-highest price.
  pub fn top_asks(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    self
      .book
      .asks_asc()
      .take(depth)
      .map(|(&p, &s)| (p, s))
      .collect()
  }
}
