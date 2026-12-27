use thiserror::Error;

/// `un-motion-frame-zenoh` の操作全般で返るエラー。
#[derive(Debug, Error)]
pub enum Error {
	#[error("UNMF live: {0}")]
	Live(&'static str),
	#[error("asset: {0}")]
	Asset(String),
	/// 版2 のデコードに失敗。
	#[error("Protocol Buffers decode failed: {0}")]
	DecodeProtobuf(#[from] prost::DecodeError),
	/// 印か版が違い、版2 のフレームではない。
	#[error("not a UNMF 2 frame")]
	NotAFrame,
	/// 版1 (MessagePack) のエンコードに失敗。
	#[error("MessagePack encode failed: {0}")]
	EncodeMessagePack(#[from] rmp_serde::encode::Error),
	/// 版1 (MessagePack) のデコードに失敗。
	#[error("MessagePack decode failed: {0}")]
	DecodeMessagePack(#[from] rmp_serde::decode::Error),
	/// Transport failure with context from the backend.
	#[error("transport error: {0}")]
	Transport(String),
}

impl Error {
	pub fn transport<E: core::fmt::Display>(err: E) -> Self {
		Self::Transport(err.to_string())
	}
}

impl From<std::io::Error> for Error {
	fn from(error: std::io::Error) -> Self {
		Self::transport(error)
	}
}
