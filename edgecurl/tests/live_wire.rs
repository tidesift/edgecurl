//! Live edgeX V2 public wire-contract integration tests (`strict-serde` + real REST & WebSocket).
//!
//! All tests in this file are `#[ignore]` so offline CI stays fast and deterministic.
//! Tier 0 (`tier0_*`) requires zero secrets and runs via `.github/workflows/live-public.yml`
//! against edgeX V2 Mainnet (`https://edgex-prod-v2.edgex.exchange` and
//! `wss://edgex-quote-prod-v2.edgex.exchange/api/v1/public/ws`).
//!
//! Official edgeX V2 documentation publishes production Mainnet endpoints only; `testnet.edgex.exchange`
//! is gated behind internal Cloudflare Access SSO.

#![cfg(all(
  feature = "std",
  feature = "ureq",
  feature = "tungstenite",
  feature = "serde"
))]

use std::{
  collections::BTreeSet,
  fmt::Write as _,
  thread,
  time::{Duration, Instant},
};

#[cfg(feature = "reqwest")]
use edgecurl::ReqwestHttpClient;
#[cfg(feature = "tokio-tungstenite")]
use edgecurl::TokioTungsteniteWsPublicClient;
use edgecurl::{
  HttpClientError, TungsteniteWsPublicClient, UreqHttpClient, WsClientOptions,
  proto::{
    BookApplyOutcome, EndpointOptions, Environment, L2BookState, RateLimitHeaders, WsPublicEvent,
    http::public::{
      GetDepth, GetFundingRatePage, GetKline, GetLatestFundingRate, GetMarketStatus, GetMetaData,
      GetMultiContractKline, GetServerTime, GetTicker,
    },
  },
  transport::{HttpClientOptions, http_types::HeaderMap},
  types::{
    ContractId, Decimal, DepthLevel, DepthType, KlineInterval, KlinePriceType, ThinVec,
    TimestampMs,
    rest::meta::MetaData,
    ws::{QuoteEventPayload, WsChannel},
  },
};

/// Pacing between edgeX V2 public REST requests.
///
/// Official edgeX V2 documentation (`https://edgex-1.gitbook.io/edgex-documentation/api-v2`,
/// section "Rate Limits") enforces fair-usage rate limiting on public endpoints (returning HTTP
/// `429 RATE_LIMIT_EXCEEDED`) without publishing a fixed numeric public requests/minute ceiling.
/// `edgecurl-proto` uses a conservative default budget of `1_200` weight per `60_000` ms
/// (`20 req/s`). Sleeping `250` ms per request caps throughput at `<= 4 req/s` (`<= 20%` of that
/// conservative budget, well below half).
const PACE_MS: u64 = 250;

/// Pacing between WebSocket `subscribe` frames to avoid burst throttling.
const WS_SUBSCRIBE_PACE_MS: u64 = 150;

fn pace() {
  thread::sleep(Duration::from_millis(PACE_MS));
}

fn pace_with_headers(headers: &HeaderMap) {
  let rl = RateLimitHeaders::parse(
    headers
      .iter()
      .filter_map(|(k, v)| Some((k.as_str(), v.to_str().ok()?))),
  );
  if let Some(wait) = rl.retry_after() {
    thread::sleep(wait.max(Duration::from_millis(PACE_MS)));
  } else {
    pace();
  }
}

fn live_http_client() -> UreqHttpClient {
  let http_opts = HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20));
  UreqHttpClient::from_options(&EndpointOptions::official(Environment::Mainnet), &http_opts)
    .expect("official edgeX Mainnet endpoint options are valid")
}

#[cfg(feature = "reqwest")]
fn live_async_http_client() -> ReqwestHttpClient {
  let http_opts = HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20));
  ReqwestHttpClient::from_options(&EndpointOptions::official(Environment::Mainnet), &http_opts)
    .expect("official edgeX Mainnet endpoint options are valid")
}

#[derive(Debug, Clone)]
struct DiscoveredContracts {
  primary_crypto: ContractId,
  secondary_crypto: ContractId,
  stock: Option<ContractId>,
  fx: Option<ContractId>,
}

fn select_contracts_from_metadata(meta: &MetaData) -> Result<DiscoveredContracts, String> {
  let contracts = meta.contract_list();
  if contracts.is_empty() {
    return Err(String::from("getMetaData returned empty contractList"));
  }

  let crypto_tradable: Vec<ContractId> = contracts
    .iter()
    .filter(|c| {
      c.enable_trade()
        && c.enable_open_position()
        && c.is_stock() != Some(true)
        && c.is_fx() != Some(true)
    })
    .map(|c| c.contract_id())
    .collect();

  let hot_crypto = contracts
    .iter()
    .find(|c| {
      c.enable_trade()
        && c.enable_open_position()
        && c.display_hot_icon()
        && c.is_stock() != Some(true)
        && c.is_fx() != Some(true)
    })
    .map(|c| c.contract_id());

  let primary_crypto = hot_crypto
    .or_else(|| crypto_tradable.first().copied())
    .or_else(|| contracts.first().map(|c| c.contract_id()))
    .ok_or_else(|| String::from("no contract available in getMetaData"))?;

  let secondary_crypto = crypto_tradable
    .iter()
    .copied()
    .find(|&id| id != primary_crypto)
    .or_else(|| {
      contracts
        .iter()
        .map(|c| c.contract_id())
        .find(|&id| id != primary_crypto)
    })
    .unwrap_or(primary_crypto);

  let stock = contracts
    .iter()
    .find(|c| c.enable_trade() && c.is_stock() == Some(true))
    .map(|c| c.contract_id());

  let fx = contracts
    .iter()
    .find(|c| c.enable_trade() && c.is_fx() == Some(true))
    .map(|c| c.contract_id());

  Ok(DiscoveredContracts {
    primary_crypto,
    secondary_crypto,
    stock,
    fx,
  })
}

fn discover_live_contracts_sync(
  client: &UreqHttpClient,
) -> Result<(MetaData, DiscoveredContracts), String> {
  let resp = client
    .execute(&GetMetaData::new())
    .map_err(|err| format!("GET /api/v2/public/meta/getMetaData failed: {err:?}"))?;
  if resp.status().as_u16() != 200 {
    return Err(format!(
      "GET /api/v2/public/meta/getMetaData returned HTTP {}",
      resp.status().as_u16()
    ));
  }
  let headers = resp.headers().clone();
  let meta = resp.into_body();
  let selected = select_contracts_from_metadata(&meta)?;
  pace_with_headers(&headers);
  Ok((meta, selected))
}

fn record_failure(failures: &mut Vec<String>, label: &str, detail: impl std::fmt::Display) {
  let entry = format!("{label}: {detail}");
  eprintln!("FAIL {entry}");
  failures.push(entry);
}

fn check_cond(failures: &mut Vec<String>, label: &str, cond: bool, detail: &str) {
  if !cond {
    record_failure(failures, label, detail);
  }
}

fn finish_live_failures(suite: &str, failures: &[String]) {
  if !failures.is_empty() {
    let mut msg = format!("{suite} recorded {} failure(s):\n", failures.len());
    for (idx, failure) in failures.iter().enumerate() {
      let _ = writeln!(msg, "  {}. {failure}", idx + 1);
    }
    panic!("{msg}");
  }
}

fn run_call<T, E: std::fmt::Debug>(
  failures: &mut Vec<String>,
  label: &str,
  result: Result<edgecurl::transport::http_types::Response<T>, HttpClientError<E>>,
) -> Option<T> {
  match result {
    Ok(resp) => {
      let status = resp.status().as_u16();
      let headers = resp.headers().clone();
      pace_with_headers(&headers);
      if status != 200 {
        record_failure(failures, label, format!("expected HTTP 200, got {status}"));
        return None;
      }
      Some(resp.into_body())
    }
    Err(err) => {
      record_failure(failures, label, format!("{err:?}"));
      pace();
      None
    }
  }
}

#[test]
#[ignore = "hits live edgeX V2 Mainnet public REST API; run via live-public.yml"]
fn tier0_public_rest_strict_serde() {
  let client = live_http_client();
  let mut failures = Vec::new();

  // 1. GetServerTime
  let server_time_ms = if let Some(st) = run_call(
    &mut failures,
    "GetServerTime (GET /api/v2/public/meta/getServerTime)",
    client.execute(&GetServerTime::new()),
  ) {
    let ms = st.time_millis().as_millis();
    check_cond(
      &mut failures,
      "GetServerTime (GET /api/v2/public/meta/getServerTime)",
      ms > 1_700_000_000_000,
      "server timeMillis is unexpectedly small",
    );
    Some(ms)
  } else {
    None
  };

  // 2. GetMetaData (dynamically discovers active crypto, stock, and FX contracts)
  let discovered = match discover_live_contracts_sync(&client) {
    Ok((meta, contracts)) => {
      check_cond(
        &mut failures,
        "GetMetaData (GET /api/v2/public/meta/getMetaData)",
        !meta.global().app_name().is_empty()
          && !meta.coin_list().is_empty()
          && !meta.contract_list().is_empty()
          && meta.global().effective_chain_id().is_some(),
        "metadata missing global config, coins, contracts, or effective chainId",
      );
      Some(contracts)
    }
    Err(err) => {
      record_failure(
        &mut failures,
        "GetMetaData (GET /api/v2/public/meta/getMetaData)",
        err,
      );
      None
    }
  };

  let Some(contracts) = discovered else {
    finish_live_failures("tier0_public_rest_strict_serde", &failures);
    return;
  };

  let primary = contracts.primary_crypto;
  let secondary = contracts.secondary_crypto;

  // 3. GetTicker (primary crypto + optional stock and FX contracts)
  if let Some(tickers) = run_call(
    &mut failures,
    "GetTicker crypto (GET /api/v2/public/quote/getTicker)",
    client.execute(&GetTicker::new(primary)),
  ) {
    check_cond(
      &mut failures,
      "GetTicker crypto (GET /api/v2/public/quote/getTicker)",
      tickers.first().is_some_and(|t| {
        t.contract_id() == primary
          && t.last_price() > Decimal::ZERO
          && t.oracle_price() > Decimal::ZERO
      }),
      "expected non-empty ticker with positive lastPrice and oraclePrice",
    );
  }

  if let Some(stock_cid) = contracts.stock
    && let Some(tickers) = run_call(
      &mut failures,
      "GetTicker stock (GET /api/v2/public/quote/getTicker)",
      client.execute(&GetTicker::new(stock_cid)),
    )
  {
    check_cond(
      &mut failures,
      "GetTicker stock (GET /api/v2/public/quote/getTicker)",
      tickers
        .first()
        .is_some_and(|t| t.contract_id() == stock_cid),
      "stock ticker contract_id mismatch or empty list",
    );
  }

  if let Some(fx_cid) = contracts.fx
    && let Some(tickers) = run_call(
      &mut failures,
      "GetTicker fx (GET /api/v2/public/quote/getTicker)",
      client.execute(&GetTicker::new(fx_cid)),
    )
  {
    check_cond(
      &mut failures,
      "GetTicker fx (GET /api/v2/public/quote/getTicker)",
      tickers.first().is_some_and(|t| t.contract_id() == fx_cid),
      "fx ticker contract_id mismatch or empty list",
    );
  }

  // 4. GetDepth (both DepthLevel::L15 and DepthLevel::L200, plus L2BookState snapshot load)
  for (label, level) in [
    (
      "GetDepth L15 (GET /api/v2/public/quote/getDepth)",
      DepthLevel::L15,
    ),
    (
      "GetDepth L200 (GET /api/v2/public/quote/getDepth)",
      DepthLevel::L200,
    ),
  ] {
    if let Some(books) = run_call(
      &mut failures,
      label,
      client.execute(&GetDepth::new(primary, level)),
    ) {
      if let Some(book) = books.first() {
        check_cond(
          &mut failures,
          label,
          book.contract_id() == primary
            && book.depth_type() == DepthType::Snapshot
            && book.level() == level.as_u32()
            && !book.bids().is_empty()
            && !book.asks().is_empty(),
          "invalid snapshot header or empty bids/asks",
        );
        let mut state = L2BookState::new(primary);
        let outcome = state.apply_order_book(book);
        check_cond(
          &mut failures,
          label,
          outcome == BookApplyOutcome::AppliedSnapshot && state.is_synced(),
          "L2BookState failed to apply REST snapshot",
        );
        if let (Some((bid, _)), Some((ask, _))) = (state.best_bid(), state.best_ask()) {
          check_cond(
            &mut failures,
            label,
            bid > Decimal::ZERO && ask >= bid,
            "crossed or non-positive top of book",
          );
        }
      } else {
        record_failure(&mut failures, label, "returned empty order book list");
      }
    }
  }

  // 5. GetKline (LAST_PRICE + cursor pagination + MARK_PRICE with time window)
  let next_cursor = if let Some(page) = run_call(
    &mut failures,
    "GetKline LAST_PRICE page 1 (GET /api/v2/public/quote/getKline)",
    client.execute(&GetKline::new(
      primary,
      KlinePriceType::LastPrice,
      KlineInterval::Minute1,
      5,
    )),
  ) {
    check_cond(
      &mut failures,
      "GetKline LAST_PRICE page 1 (GET /api/v2/public/quote/getKline)",
      !page.data_list().is_empty()
        && page
          .data_list()
          .iter()
          .all(|k| k.contract_id() == primary && k.kline_type() == KlineInterval::Minute1),
      "empty kline list or unexpected contract/interval",
    );
    page.next_page_offset_data().cloned()
  } else {
    None
  };

  if let Some(cursor) = next_cursor
    && let Some(page2) = run_call(
      &mut failures,
      "GetKline LAST_PRICE page 2 cursor (GET /api/v2/public/quote/getKline)",
      client.execute(
        &GetKline::new(
          primary,
          KlinePriceType::LastPrice,
          KlineInterval::Minute1,
          2,
        )
        .with_offset_data(cursor),
      ),
    )
  {
    check_cond(
      &mut failures,
      "GetKline LAST_PRICE page 2 cursor (GET /api/v2/public/quote/getKline)",
      !page2.data_list().is_empty(),
      "cursor page 2 returned empty dataList",
    );
  }

  let mut mark_kline = GetKline::new(primary, KlinePriceType::MarkPrice, KlineInterval::Hour1, 3);
  if let Some(now_ms) = server_time_ms {
    mark_kline = mark_kline
      .with_filter_begin_kline_time_inclusive(TimestampMs::new(now_ms - 86_400_000))
      .with_filter_end_kline_time_exclusive(TimestampMs::new(now_ms + 60_000));
  }
  if let Some(mark_page) = run_call(
    &mut failures,
    "GetKline MARK_PRICE (GET /api/v2/public/quote/getKline)",
    client.execute(&mark_kline),
  ) {
    check_cond(
      &mut failures,
      "GetKline MARK_PRICE (GET /api/v2/public/quote/getKline)",
      !mark_page.data_list().is_empty()
        && mark_page
          .data_list()
          .iter()
          .all(|k| k.price_type() == KlinePriceType::MarkPrice),
      "empty MARK_PRICE kline list or wrong priceType",
    );
  }

  // 6. GetMultiContractKline
  let multi_ids = if secondary != primary {
    ThinVec::from([primary, secondary])
  } else {
    ThinVec::from([primary])
  };
  let expected_multi_len = multi_ids.len();
  if let Some(multi) = run_call(
    &mut failures,
    "GetMultiContractKline (GET /api/v2/public/quote/getMultiContractKline)",
    client.execute(&GetMultiContractKline::new(
      multi_ids,
      KlinePriceType::LastPrice,
      KlineInterval::Minute1,
      3,
    )),
  ) {
    check_cond(
      &mut failures,
      "GetMultiContractKline (GET /api/v2/public/quote/getMultiContractKline)",
      multi.len() == expected_multi_len && multi.iter().all(|m| !m.kline_list().is_empty()),
      "unexpected batch length or empty per-contract klineList",
    );
  }

  // 7. GetMarketStatus (global + primary crypto + optional stock contract)
  if let Some(global_status) = run_call(
    &mut failures,
    "GetMarketStatus global (GET /api/v2/public/quote/getMarketStatus)",
    client.execute(&GetMarketStatus::new()),
  ) {
    check_cond(
      &mut failures,
      "GetMarketStatus global (GET /api/v2/public/quote/getMarketStatus)",
      global_status.contract_id().is_zero(),
      "global getMarketStatus expected contractId == 0",
    );
  }

  if let Some(crypto_status) = run_call(
    &mut failures,
    "GetMarketStatus crypto (GET /api/v2/public/quote/getMarketStatus)",
    client.execute(&GetMarketStatus::new().with_contract_id(primary)),
  ) {
    check_cond(
      &mut failures,
      "GetMarketStatus crypto (GET /api/v2/public/quote/getMarketStatus)",
      crypto_status.contract_id() == primary,
      "crypto getMarketStatus contractId mismatch",
    );
  }

  if let Some(stock_cid) = contracts.stock
    && let Some(stock_status) = run_call(
      &mut failures,
      "GetMarketStatus stock (GET /api/v2/public/quote/getMarketStatus)",
      client.execute(&GetMarketStatus::new().with_contract_id(stock_cid)),
    )
  {
    check_cond(
      &mut failures,
      "GetMarketStatus stock (GET /api/v2/public/quote/getMarketStatus)",
      stock_status.contract_id() == stock_cid,
      "stock getMarketStatus contractId mismatch",
    );
  }

  // 8. GetLatestFundingRate
  if let Some(latest_fr) = run_call(
    &mut failures,
    "GetLatestFundingRate (GET /api/v2/public/funding/getLatestFundingRate)",
    client.execute(&GetLatestFundingRate::new(primary)),
  ) {
    check_cond(
      &mut failures,
      "GetLatestFundingRate (GET /api/v2/public/funding/getLatestFundingRate)",
      latest_fr
        .first()
        .is_some_and(|fr| fr.contract_id() == primary && fr.funding_rate_interval_min() > 0),
      "expected non-empty funding rate with positive interval",
    );
  }

  // 9. GetFundingRatePage (default + settlement-only filter)
  if let Some(fr_page) = run_call(
    &mut failures,
    "GetFundingRatePage (GET /api/v2/public/funding/getFundingRatePage)",
    client.execute(&GetFundingRatePage::new(primary, 5)),
  ) {
    check_cond(
      &mut failures,
      "GetFundingRatePage (GET /api/v2/public/funding/getFundingRatePage)",
      !fr_page.data_list().is_empty()
        && fr_page
          .data_list()
          .iter()
          .all(|fr| fr.contract_id() == primary),
      "empty funding rate page or contractId mismatch",
    );
  }

  if let Some(settle_page) = run_call(
    &mut failures,
    "GetFundingRatePage settlement (GET /api/v2/public/funding/getFundingRatePage)",
    client.execute(&GetFundingRatePage::new(primary, 5).with_filter_settlement_funding_rate(true)),
  ) {
    check_cond(
      &mut failures,
      "GetFundingRatePage settlement (GET /api/v2/public/funding/getFundingRatePage)",
      !settle_page.data_list().is_empty()
        && settle_page
          .data_list()
          .iter()
          .all(|fr| fr.contract_id() == primary && fr.is_settlement()),
      "empty settlement funding page or non-settlement row returned",
    );
  }

  finish_live_failures("tier0_public_rest_strict_serde", &failures);
}

#[cfg(feature = "reqwest")]
#[tokio::test]
#[ignore = "hits live edgeX V2 Mainnet public REST API via reqwest; run via live-public.yml"]
async fn tier0_public_rest_strict_serde_async() {
  let client = live_async_http_client();
  let mut failures = Vec::new();

  if let Some(st) = run_call(
    &mut failures,
    "async GetServerTime",
    client.execute(&GetServerTime::new()).await,
  ) {
    check_cond(
      &mut failures,
      "async GetServerTime",
      st.time_millis().as_millis() > 1_700_000_000_000,
      "server timeMillis is unexpectedly small",
    );
  }

  let primary = if let Some(meta) = run_call(
    &mut failures,
    "async GetMetaData",
    client.execute(&GetMetaData::new()).await,
  ) {
    match select_contracts_from_metadata(&meta) {
      Ok(c) => Some(c.primary_crypto),
      Err(err) => {
        record_failure(&mut failures, "async GetMetaData", err);
        None
      }
    }
  } else {
    None
  };

  if let Some(cid) = primary {
    if let Some(tickers) = run_call(
      &mut failures,
      "async GetTicker",
      client.execute(&GetTicker::new(cid)).await,
    ) {
      check_cond(
        &mut failures,
        "async GetTicker",
        tickers.first().is_some_and(|t| t.contract_id() == cid),
        "empty ticker or contractId mismatch",
      );
    }

    if let Some(books) = run_call(
      &mut failures,
      "async GetDepth L15",
      client.execute(&GetDepth::new(cid, DepthLevel::L15)).await,
    ) {
      check_cond(
        &mut failures,
        "async GetDepth L15",
        books
          .first()
          .is_some_and(|b| b.contract_id() == cid && !b.bids().is_empty() && !b.asks().is_empty()),
        "empty order book snapshot",
      );
    }
  }

  finish_live_failures("tier0_public_rest_strict_serde_async", &failures);
}

#[test]
#[ignore = "hits live edgeX V2 Mainnet Public WebSocket via tungstenite; run via live-public.yml"]
fn tier0_public_ws_strict_serde_sync() {
  let http = live_http_client();
  let (_, contracts) =
    discover_live_contracts_sync(&http).expect("failed to discover contracts via getMetaData");
  let cid = contracts.primary_crypto;

  let mut ws = TungsteniteWsPublicClient::connect_default(&WsClientOptions::mainnet())
    .expect("sync Public WS connect failed");
  let mut failures = Vec::new();

  // 1. Local TransportConnected followed by server `connected` handshake with non-empty `sid`.
  match ws.next_event(Some(Duration::from_secs(5))) {
    Ok(Some(WsPublicEvent::TransportConnected)) => {}
    other => record_failure(
      &mut failures,
      "sync WS TransportConnected",
      format!("expected TransportConnected, got {other:?}"),
    ),
  }

  match ws.next_event(Some(Duration::from_secs(10))) {
    Ok(Some(WsPublicEvent::Connected(c))) => {
      check_cond(
        &mut failures,
        "sync WS Connected",
        !c.sid().as_str().is_empty(),
        "server connected sid is empty",
      );
    }
    other => record_failure(
      &mut failures,
      "sync WS Connected",
      format!("expected Connected greeting, got {other:?}"),
    ),
  }

  // 2. Subscribe to all 8 public WsChannel variants (9 topics, covering both L15 and L200 depth).
  let depth15 = WsChannel::depth(cid, DepthLevel::L15);
  let channels = [
    WsChannel::Metadata,
    WsChannel::Ticker(cid),
    WsChannel::TickerAll1s,
    depth15,
    WsChannel::depth(cid, DepthLevel::L200),
    WsChannel::Trades(cid),
    WsChannel::kline(KlinePriceType::LastPrice, cid, KlineInterval::Minute1),
    WsChannel::FundingRate(cid),
    WsChannel::FundingRateAll,
  ];
  let expected_names: BTreeSet<String> = channels
    .iter()
    .map(|ch| ch.channel_name().as_str().to_owned())
    .collect();
  let depth15_name = depth15.channel_name().as_str().to_owned();

  for ch in channels {
    if let Err(err) = ws.subscribe_channel(ch) {
      record_failure(&mut failures, "sync WS subscribe", format!("{ch}: {err:?}"));
    }
    thread::sleep(Duration::from_millis(WS_SUBSCRIBE_PACE_MS));
  }

  let mut acked = BTreeSet::new();
  let mut quoted = BTreeSet::new();
  let mut book = L2BookState::new(cid);
  let mut book_snapshot_applied = false;
  let mut book_delta_applied = false;

  let deadline = Instant::now() + Duration::from_secs(30);
  while Instant::now() < deadline
    && (acked.len() < expected_names.len()
      || quoted.len() < expected_names.len()
      || !book_snapshot_applied)
  {
    match ws.next_event(Some(Duration::from_secs(5))) {
      Ok(Some(WsPublicEvent::Subscribed(s))) => {
        acked.insert(s.channel().to_owned());
      }
      Ok(Some(WsPublicEvent::QuoteEvent(ev))) => {
        let ch = ev.channel().to_owned();
        if !ev.payload().is_empty() {
          quoted.insert(ch.clone());
        }
        if ch == depth15_name
          && let QuoteEventPayload::Depth(books) = ev.payload()
        {
          for ob in books.iter() {
            match book.apply_order_book(ob) {
              BookApplyOutcome::AppliedSnapshot => {
                book_snapshot_applied = true;
              }
              BookApplyOutcome::AppliedDelta => {
                book_delta_applied = true;
              }
              BookApplyOutcome::IgnoredStale | BookApplyOutcome::IgnoredOther => {}
              BookApplyOutcome::NeedsResync => {
                record_failure(
                  &mut failures,
                  "sync WS L2BookState",
                  format!("unexpected NeedsResync on {depth15_name}: {ob:?}"),
                );
              }
            }
          }
        }
      }
      Ok(_) => {}
      Err(err) => {
        record_failure(&mut failures, "sync WS next_event", format!("{err:?}"));
        break;
      }
    }
  }

  for name in &expected_names {
    if !acked.contains(name) {
      record_failure(
        &mut failures,
        "sync WS subscribed ack",
        format!("missing subscribed ack for `{name}`"),
      );
    }
    if !quoted.contains(name) {
      record_failure(
        &mut failures,
        "sync WS quote-event",
        format!("missing non-empty quote-event snapshot for `{name}`"),
      );
    }
  }

  check_cond(
    &mut failures,
    "sync WS L2BookState",
    book_snapshot_applied && book.is_synced(),
    "did not apply depth.15 snapshot into L2BookState",
  );
  if let (Some((bid, _)), Some((ask, _))) = (book.best_bid(), book.best_ask()) {
    check_cond(
      &mut failures,
      "sync WS L2BookState top of book",
      bid > Decimal::ZERO && ask >= bid,
      "crossed or non-positive WS order book",
    );
  } else {
    record_failure(
      &mut failures,
      "sync WS L2BookState top of book",
      "missing best_bid or best_ask after WS snapshot",
    );
  }
  eprintln!(
    "OK sync WS: acked={}/{} quoted={}/{} book_synced={} delta_applied={}",
    acked.len(),
    expected_names.len(),
    quoted.len(),
    expected_names.len(),
    book.is_synced(),
    book_delta_applied,
  );

  // 3. Unsubscribe from depth.15 and confirm server `unsubscribed` acknowledgement.
  if let Err(err) = ws.unsubscribe_channel(depth15) {
    record_failure(&mut failures, "sync WS unsubscribe", format!("{err:?}"));
  } else {
    let mut unsub_confirmed = false;
    let unsub_deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < unsub_deadline && !unsub_confirmed {
      match ws.next_event(Some(Duration::from_secs(2))) {
        Ok(Some(WsPublicEvent::Unsubscribed(u))) if u.channel() == depth15_name => {
          unsub_confirmed = true;
        }
        Ok(_) => {}
        Err(err) => {
          record_failure(
            &mut failures,
            "sync WS unsubscribe drain",
            format!("{err:?}"),
          );
          break;
        }
      }
    }
    check_cond(
      &mut failures,
      "sync WS unsubscribe ack",
      unsub_confirmed,
      "did not receive server unsubscribed ack for depth.15",
    );
  }

  if let Err(err) = ws.close() {
    record_failure(&mut failures, "sync WS close", format!("{err:?}"));
  }

  finish_live_failures("tier0_public_ws_strict_serde_sync", &failures);
}

#[cfg(feature = "tokio-tungstenite")]
#[tokio::test]
#[ignore = "hits live edgeX V2 Mainnet Public WebSocket via tokio-tungstenite; run via live-public.yml"]
async fn tier0_public_ws_strict_serde_async() {
  let http = live_http_client();
  let (_, contracts) =
    discover_live_contracts_sync(&http).expect("failed to discover contracts via getMetaData");
  let cid = contracts.primary_crypto;

  let mut ws = TokioTungsteniteWsPublicClient::connect_default(&WsClientOptions::mainnet())
    .await
    .expect("async Public WS connect failed");
  let mut failures = Vec::new();

  match tokio::time::timeout(Duration::from_secs(5), ws.next_event()).await {
    Ok(Ok(WsPublicEvent::TransportConnected)) => {}
    other => record_failure(
      &mut failures,
      "async WS TransportConnected",
      format!("expected TransportConnected, got {other:?}"),
    ),
  }

  match tokio::time::timeout(Duration::from_secs(10), ws.next_event()).await {
    Ok(Ok(WsPublicEvent::Connected(c))) => {
      check_cond(
        &mut failures,
        "async WS Connected",
        !c.sid().as_str().is_empty(),
        "server connected sid is empty",
      );
    }
    other => record_failure(
      &mut failures,
      "async WS Connected",
      format!("expected Connected greeting, got {other:?}"),
    ),
  }

  let ticker_ch = WsChannel::Ticker(cid);
  let depth_ch = WsChannel::depth(cid, DepthLevel::L15);
  let ticker_name = ticker_ch.channel_name().as_str().to_owned();
  let depth_name = depth_ch.channel_name().as_str().to_owned();

  for ch in [ticker_ch, depth_ch] {
    if let Err(err) = ws.subscribe_channel(ch).await {
      record_failure(
        &mut failures,
        "async WS subscribe",
        format!("{ch}: {err:?}"),
      );
    }
    tokio::time::sleep(Duration::from_millis(WS_SUBSCRIBE_PACE_MS)).await;
  }

  let mut quoted = BTreeSet::new();
  let deadline = Instant::now() + Duration::from_secs(20);
  while Instant::now() < deadline && quoted.len() < 2 {
    match tokio::time::timeout(Duration::from_secs(5), ws.next_event()).await {
      Ok(Ok(WsPublicEvent::QuoteEvent(ev))) => {
        if !ev.payload().is_empty() {
          quoted.insert(ev.channel().to_owned());
        }
      }
      Ok(Ok(_)) => {}
      Ok(Err(err)) => {
        record_failure(&mut failures, "async WS next_event", format!("{err:?}"));
        break;
      }
      Err(_) => {}
    }
  }

  for expected in [&ticker_name, &depth_name] {
    if !quoted.contains(expected) {
      record_failure(
        &mut failures,
        "async WS quote-event",
        format!("missing quote-event snapshot for `{expected}`"),
      );
    }
  }

  if let Err(err) = ws.unsubscribe_channel(depth_ch).await {
    record_failure(&mut failures, "async WS unsubscribe", format!("{err:?}"));
  } else {
    let mut unsub_confirmed = false;
    let unsub_deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < unsub_deadline && !unsub_confirmed {
      match tokio::time::timeout(Duration::from_secs(2), ws.next_event()).await {
        Ok(Ok(WsPublicEvent::Unsubscribed(u))) if u.channel() == depth_name => {
          unsub_confirmed = true;
        }
        Ok(Ok(_)) | Err(_) => {}
        Ok(Err(err)) => {
          record_failure(
            &mut failures,
            "async WS unsubscribe drain",
            format!("{err:?}"),
          );
          break;
        }
      }
    }
    check_cond(
      &mut failures,
      "async WS unsubscribe ack",
      unsub_confirmed,
      "did not receive server unsubscribed ack",
    );
  }

  if let Err(err) = ws.close().await {
    record_failure(&mut failures, "async WS close", format!("{err:?}"));
  }

  finish_live_failures("tier0_public_ws_strict_serde_async", &failures);
}
