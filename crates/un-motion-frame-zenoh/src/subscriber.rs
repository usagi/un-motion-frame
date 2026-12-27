use std::{
	collections::HashMap,
	sync::Mutex,
	time::{Duration, Instant},
};

use crossbeam_channel::Receiver;
use un_motion_frame::UNMotionFrame;

use crate::{Error, ZenohTopicStrategy, decode_frame, decode_frame_v1};

/// Subscriber が受信した 1 メッセージ。Subscriber は通常これをすぐに `UNMotionFrame` へデコードする。
#[derive(Clone, Debug)]
pub struct ReceivedMessage {
	pub key_expr: String,
	pub payload: Vec<u8>,
}

/// バックエンドが返す subscription の「生存ハンドル」と receiver を 1 つにまとめたもの。
///
/// `keep_alive` は UNLink subscriber 等を drop されないように保持するための任意の型。
/// Subscriber 側はこれを掴んでおく以外の用途では参照しない。
pub struct SubscriptionHandle {
	pub rx: Receiver<ReceivedMessage>,
	pub keep_alive: Box<dyn std::any::Any + Send>,
}

impl SubscriptionHandle {
	pub fn new(rx: Receiver<ReceivedMessage>, keep_alive: Box<dyn std::any::Any + Send>) -> Self {
		Self { rx, keep_alive }
	}

	pub fn from_rx(rx: Receiver<ReceivedMessage>) -> Self {
		Self {
			rx,
			keep_alive: Box::new(()),
		}
	}
}

/// Subscriber のバックエンドが満たす最低限の契約。
pub trait SubscriberBackend {
	fn declare_frame_subscriber(&mut self, key_expr: &str) -> Result<SubscriptionHandle, Error>;
}

/// 届いた便を、版に合わせて読む。
///
/// 1つの送り手が版1 と版2 の両方を送る時は、版2 が来ている間だけ版1 を捨てる。
/// 同じ送り手かどうかは `sender_id` と `stream_id` の組で見る。`sender_id` の無い版1 は捨てない。
#[derive(Debug)]
pub struct FrameReader {
	strategy: ZenohTopicStrategy,
	newer: HashMap<(String, Option<String>), Instant>,
}

impl FrameReader {
	/// 版2 がこれだけ途切れたら、版1 へ戻る。
	pub const FALLBACK: Duration = Duration::from_secs(1);

	pub fn new(strategy: ZenohTopicStrategy) -> Self {
		Self {
			strategy,
			newer: HashMap::new(),
		}
	}

	/// `now` は受け取った時刻。捨てる便と、知らない版の便は `Ok(None)`。
	pub fn read(&mut self, message: &ReceivedMessage, now: Instant) -> Result<Option<UNMotionFrame>, Error> {
		let sender = |frame: &UNMotionFrame| Some((frame.sender_id.clone()?, frame.header.stream_id.clone()));
		let fresh = |at: &Instant| now.saturating_duration_since(*at) < Self::FALLBACK;
		match self.strategy.major_of(&message.key_expr) {
			Some(1) => {
				let frame = decode_frame_v1(&message.payload)?;
				let covered = sender(&frame).and_then(|s| self.newer.get(&s)).is_some_and(fresh);
				Ok((!covered).then_some(frame))
			}
			Some(2) => {
				let frame = decode_frame(&message.payload)?;
				if let Some(sender) = sender(&frame) {
					if !self.newer.contains_key(&sender) {
						self.newer.retain(|_, at| fresh(at));
					}
					self.newer.insert(sender, now);
				}
				Ok(Some(frame))
			}
			_ => Ok(None),
		}
	}
}

/// UNMotionFrame を UNLink (またはモック) から受信するエントリーポイント。
///
/// 内部に [`crossbeam_channel::Receiver`] を持つので、Subscriber を `Send` で別スレッドへ移して
/// `try_recv_frame` / `recv_frame_timeout` でポーリングするか、`rx()` を取り出して
/// `crossbeam_channel::select!` に組み込むかが想定 usage。
pub struct Subscriber {
	rx: Receiver<ReceivedMessage>,
	_keep_alive: Box<dyn std::any::Any + Send>,
	strategy: ZenohTopicStrategy,
	reader: Mutex<FrameReader>,
}

impl Subscriber {
	pub fn declare_live<B: SubscriberBackend>(backend: &mut B, strategy: ZenohTopicStrategy) -> Result<Self, Error> {
		let handle = backend.declare_frame_subscriber(&strategy.live_subscription()?)?;
		Ok(Self::from_handle(handle, strategy))
	}

	pub fn decode_live(&self, msg: &ReceivedMessage) -> Result<un_motion_frame::live::LiveFrame, Error> {
		let live = crate::decode_live(&msg.payload)?;
		if self.strategy.schema_major != 2 || self.strategy.live_key(live.frame())? != msg.key_expr {
			return Err(Error::Live("unexpected topic"));
		}
		Ok(live)
	}

	pub fn declare<B: SubscriberBackend>(backend: &mut B, strategy: ZenohTopicStrategy) -> Result<Self, Error> {
		let handle = backend.declare_frame_subscriber(&strategy.subscribe_key_expr())?;
		Ok(Self::from_handle(handle, strategy))
	}

	/// 版1 の送り手も聞く。`rx()` から直に取り出す時は、[`FrameReader`] で読む。
	pub fn declare_with_v1<B: SubscriberBackend>(backend: &mut B, strategy: ZenohTopicStrategy) -> Result<Self, Error> {
		let handle = backend.declare_frame_subscriber(&format!("{}/**", strategy.base_key_expr.trim_end_matches('/')))?;
		Ok(Self::from_handle(handle, strategy))
	}

	/// 既存の receiver を直接受け取って Subscriber に変換する (テスト用に主に使う)。
	pub fn from_handle(handle: SubscriptionHandle, strategy: ZenohTopicStrategy) -> Self {
		Self {
			rx: handle.rx,
			_keep_alive: handle.keep_alive,
			reader: Mutex::new(FrameReader::new(strategy.clone())),
			strategy,
		}
	}

	pub fn strategy(&self) -> &ZenohTopicStrategy {
		&self.strategy
	}

	pub fn rx(&self) -> &Receiver<ReceivedMessage> {
		&self.rx
	}

	/// 未処理メッセージを 1 件だけ取り出す。空ならただちに `Ok(None)`。
	pub fn try_recv_message(&self) -> Option<ReceivedMessage> {
		self.rx.try_recv().ok()
	}

	/// 次の UNMotionFrame を取り出す。空なら `Ok(None)`。
	pub fn try_recv_frame(&self) -> Result<Option<UNMotionFrame>, Error> {
		while let Ok(message) = self.rx.try_recv() {
			if let Some(frame) = self.read(&message)? {
				return Ok(Some(frame));
			}
		}
		Ok(None)
	}

	/// 指定時間まで待って 1 件取り出す。timeout で `Ok(None)`。
	pub fn recv_frame_timeout(&self, timeout: Duration) -> Result<Option<UNMotionFrame>, Error> {
		let end = Instant::now() + timeout;
		while let Ok(message) = self.rx.recv_deadline(end) {
			if let Some(frame) = self.read(&message)? {
				return Ok(Some(frame));
			}
		}
		Ok(None)
	}

	fn read(&self, message: &ReceivedMessage) -> Result<Option<UNMotionFrame>, Error> {
		self.reader.lock().unwrap_or_else(|e| e.into_inner()).read(message, Instant::now())
	}
}

#[cfg(feature = "zenoh-transport")]
pub use real::ZenohSubscriberBackend;

#[cfg(feature = "zenoh-transport")]
mod real {
	use un_link_session::Session;

	use super::{ReceivedMessage, SubscriberBackend, SubscriptionHandle};
	use crate::{Error, ZenohSessionConfig};

	/// UNLink セッションをラップした Subscriber バックエンド。
	#[derive(Clone)]
	pub struct ZenohSubscriberBackend {
		session: Session,
	}

	impl ZenohSubscriberBackend {
		pub fn open_default() -> Result<Self, Error> {
			Self::open(&ZenohSessionConfig::default())
		}

		/// connect endpoint や scouting policy を指定してセッションを開く。
		pub fn open(config: &ZenohSessionConfig) -> Result<Self, Error> {
			let session = config.open_link()?;
			Ok(Self { session })
		}

		pub fn from_session(session: Session) -> Self {
			Self { session }
		}

		pub fn session(&self) -> &Session {
			&self.session
		}
	}

	impl core::fmt::Debug for ZenohSubscriberBackend {
		fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
			f.debug_struct("ZenohSubscriberBackend").finish_non_exhaustive()
		}
	}

	impl SubscriberBackend for ZenohSubscriberBackend {
		fn declare_frame_subscriber(&mut self, key_expr: &str) -> Result<SubscriptionHandle, Error> {
			let (tx, rx) = crossbeam_channel::unbounded::<ReceivedMessage>();
			let subscriber = self
				.session
				.on_motion(key_expr, move |sample| {
					let key = sample.key_expr().as_str().to_string();
					let payload = sample.payload().to_bytes().to_vec();
					// 受信側が drop されたあとは送信失敗するが、その場合は黙って捨てる
					// (Subscriber が drop された後の UNLink からのコールバックは正常)。
					let _ = tx.send(ReceivedMessage { key_expr: key, payload });
				})
				.map_err(|e| Error::transport(format!("UNLink declare_subscriber failed on {key_expr}: {e}")))?;

			Ok(SubscriptionHandle::new(rx, Box::new(subscriber)))
		}
	}
}
