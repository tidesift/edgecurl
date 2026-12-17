//! Unified Asset / Spot API REST operations routed to `EndpointHost::SpotRest`
//! (`https://spot.edgex.exchange/api/v1/private/unified-asset/*`).

use edgecurl_types::{
  Utf8Bytes,
  rest::private::asset::{
    AssetFlowAttemptRequest, AssetFlowFee, DepositTxData, Eip712TypedDataResponse,
    GetDepositDataRequest, SubmitAssetFlowRequest, SubmitAssetFlowResponse,
  },
};
use tidecurl_utils::JsonCodec;
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::{
    account::encode_private_post,
    operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_edgex_response},
  },
  network::EndpointHost,
};

/// Quotes the fee for a deposit or withdrawal asset flow
/// (`POST https://spot.edgex.exchange/api/v1/private/unified-asset/getFeeByAssetFlow`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostGetFeeByAssetFlow {
  /// Asset flow attempt wrapper.
  request: AssetFlowAttemptRequest,
}

impl HttpOperation for PostGetFeeByAssetFlow {
  type Response = AssetFlowFee;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.attempt().amount().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "asset flow attempt amount must be strictly positive",
      )));
    }
    encode_private_post(
      EndpointHost::SpotRest,
      "/api/v1/private/unified-asset/getFeeByAssetFlow",
      &self.request,
      AuthRequirement::TransportHmac,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches server-supplied dynamic EIP-712 typed data to sign for a Unified Asset withdrawal
/// (`POST https://spot.edgex.exchange/api/v1/private/unified-asset/getEIP712Data`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostGetEip712Data {
  /// Fee-adjusted withdrawal attempt wrapper.
  request: AssetFlowAttemptRequest,
}

impl HttpOperation for PostGetEip712Data {
  type Response = Eip712TypedDataResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.attempt().amount().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "getEIP712Data attempt amount must be strictly positive",
      )));
    }
    encode_private_post(
      EndpointHost::SpotRest,
      "/api/v1/private/unified-asset/getEIP712Data",
      &self.request,
      AuthRequirement::TransportHmac,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches unsigned EVM deposit calldata for an on-chain deposit flow
/// (`POST https://spot.edgex.exchange/api/v1/private/unified-asset/getDepositData`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostGetDepositData {
  /// Deposit attempt and optional passthrough metadata.
  request: GetDepositDataRequest,
}

impl HttpOperation for PostGetDepositData {
  type Response = DepositTxData;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.attempt().amount().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "getDepositData attempt amount must be strictly positive",
      )));
    }
    encode_private_post(
      EndpointHost::SpotRest,
      "/api/v1/private/unified-asset/getDepositData",
      &self.request,
      AuthRequirement::TransportHmac,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Submits an EIP-712 wallet-signed Unified Asset withdrawal flow
/// (`POST https://spot.edgex.exchange/api/v1/private/unified-asset/submitAssetFlow`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostSubmitAssetFlow {
  /// Signed asset flow submission request.
  request: SubmitAssetFlowRequest,
}

impl HttpOperation for PostSubmitAssetFlow {
  type Response = SubmitAssetFlowResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.attempt().amount().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "submitAssetFlow attempt amount must be strictly positive",
      )));
    }
    if !self.request.user_signature().is_valid() {
      return Err(EncodeError::InvalidHexData(
        edgecurl_types::InvalidHexDataError::new(),
      ));
    }
    encode_private_post(
      EndpointHost::SpotRest,
      "/api/v1/private/unified-asset/submitAssetFlow",
      &self.request,
      AuthRequirement::TransportHmacAndL2Eip712,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}
