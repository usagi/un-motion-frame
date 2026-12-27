use un_motion_frame::UNMotionFrame;

use crate::{Error, ZenohTopicStrategy, encode_frame, encode_frame_v1};

/// Publisher のバックエンドが満たす最低限の契約。
///
/// 「指定された key に payload を put する」だけを抽象化することで、UNLink セッションを実際に
/// 開いた状態と、テスト用 InMemory バックエンドを同じコードで使い分けられるようにする。
pub trait PublisherBackend: Send {
	fn put(&mut self, key_expr: &str, payload: &[u8]) -> Result<(), Error>;
}

/// UNMotionFrame を UNLink (またはモック) に publish するエントリーポイント。
///
/// `Publisher` 自体は backend (`PublisherBackend`) と key 構築規約 (`ZenohTopicStrategy`)
/// を保持するだけで、本物の UNLink セッションは [`ZenohSessionBackend`] が握っている。
pub struct Publisher<B: PublisherBackend> {
	backend: B,
	strategy: ZenohTopicStrategy,
	sender_id: String,
	v1: bool,
}

/// 起動ごと、Publisher ごとに重ならない値。
fn new_sender_id() -> String {
	use std::hash::{BuildHasher, RandomState};
	format!("{:016x}{:016x}", RandomState::new().hash_one(0), RandomState::new().hash_one(1))
}

impl<B: PublisherBackend> Publisher<B> {
	pub fn send_live(&mut self, live: &un_motion_frame::live::LiveFrame) -> Result<(), Error> {
		if self.v1 || self.strategy.schema_major != 2 {
			return Err(Error::Live("incompatible publisher"));
		}
		self.backend.put(&self.strategy.live_key(live.frame())?, &crate::encode_live(live))
	}

	pub fn new(backend: B) -> Self {
		Self {
			backend,
			strategy: ZenohTopicStrategy::default(),
			sender_id: new_sender_id(),
			v1: false,
		}
	}

	/// 版1 だけを読める相手のために、`<base>/v1` へも送る。本人以外の体は、版1 では送らない。
	pub fn with_v1(mut self, enabled: bool) -> Self {
		self.v1 = enabled;
		self
	}

	pub fn with_strategy(mut self, strategy: ZenohTopicStrategy) -> Self {
		self.strategy = strategy;
		self
	}

	pub fn strategy(&self) -> &ZenohTopicStrategy {
		&self.strategy
	}

	pub fn backend(&self) -> &B {
		&self.backend
	}

	pub fn backend_mut(&mut self) -> &mut B {
		&mut self.backend
	}

	pub fn into_backend(self) -> B {
		self.backend
	}

	/// `frame` をエンコードして strategy が指定する key に put する。
	///
	/// `sender_id` が無ければ、この Publisher の値を入れる。
	pub fn send(&mut self, frame: &UNMotionFrame) -> Result<(), Error> {
		let named;
		let frame = if frame.sender_id.is_some() {
			frame
		} else {
			named = UNMotionFrame {
				sender_id: Some(self.sender_id.clone()),
				..frame.clone()
			};
			&named
		};
		self.backend.put(&self.strategy.key_expr_for_frame(frame), &encode_frame(frame)?)?;
		if self.v1
			&& let Some(payload) = encode_frame_v1(frame)?
		{
			let key_expr = self.strategy.clone().with_schema_major(1).key_expr_for_frame(frame);
			self.backend.put(&key_expr, &payload)?;
		}
		Ok(())
	}
}

impl<B: PublisherBackend + core::fmt::Debug> core::fmt::Debug for Publisher<B> {
	fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
		f.debug_struct("Publisher")
			.field("backend", &self.backend)
			.field("strategy", &self.strategy)
			.finish()
	}
}

#[cfg(feature = "zenoh-transport")]
pub use real::ZenohSessionBackend;

#[cfg(feature = "zenoh-transport")]
mod real {
	use un_link_session::Session;

	use super::PublisherBackend;
	use crate::{Error, ZenohSessionConfig};

	/// UNLink セッションをラップした Publisher バックエンド。
	pub struct ZenohSessionBackend {
		session: Session,
	}

	impl ZenohSessionBackend {
		/// 既定設定 (`local IPC`) でセッションを開く。
		pub fn open_default() -> Result<Self, Error> {
			Self::open(&ZenohSessionConfig::default())
		}

		/// listen endpoint や scouting policy を指定してセッションを開く。
		pub fn open(config: &ZenohSessionConfig) -> Result<Self, Error> {
			let session = config.open_link()?;
			Ok(Self { session })
		}

		/// 既存の `un_link_session::Session` を引き取る (Publisher と Subscriber でセッションを共有したい場合)。
		pub fn from_session(session: Session) -> Self {
			Self { session }
		}

		pub fn session(&self) -> &Session {
			&self.session
		}
	}

	impl core::fmt::Debug for ZenohSessionBackend {
		fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
			f.debug_struct("ZenohSessionBackend").finish_non_exhaustive()
		}
	}

	impl PublisherBackend for ZenohSessionBackend {
		fn put(&mut self, key_expr: &str, payload: &[u8]) -> Result<(), Error> {
			self.session.motion(key_expr, payload).map_err(Error::transport)
		}
	}
}
