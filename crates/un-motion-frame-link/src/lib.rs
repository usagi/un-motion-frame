//! UNMF 2.0 transport bindings. A route names exactly one independent connection.
//! Allocate one Inbox per actor. Never route by untrusted sender or display name.
use motion::{Subject, UNMotionFrame, live::*};
use std::{collections::HashMap, io};
pub mod host;
pub use un_link as link;
pub use un_motion_frame as motion;
use un_motion_frame_zenoh::{decode_live, encode_live};
pub type Result<T> = std::result::Result<T, io::Error>;
fn invalid(reason: &str) -> io::Error {
	io::Error::new(io::ErrorKind::InvalidData, reason)
}

/// One publisher per logical input. Sparse updates and partial releases must
/// share the ordered queue. Only the dedicated Voice feed is replaceable.
pub struct Output {
	feed: link::Feed,
	subject: Subject,
	sender: String,
	stream: Option<String>,
	sequence: u64,
	voice_only: bool,
}
impl Output {
	pub fn new(subject: Subject, sender: String, stream: Option<String>) -> Result<Self> {
		let result = Self {
			feed: link::Feed::default(),
			subject,
			sender,
			stream,
			sequence: 0,
			voice_only: false,
		};
		result.encode(UNMotionFrame::new(0), Controls::default())?;
		Ok(result)
	}
	pub fn voice(sender: String, stream: String) -> Result<Self> {
		let mut out = Self::new(Subject::default(), sender, Some(stream))?;
		out.voice_only = true;
		Ok(out)
	}
	pub fn expose(&self, routes: &mut link::Routes, topic: &str) -> Result<()> {
		routes.expose(topic, &self.feed, None)
	}
	fn encode(&self, mut f: UNMotionFrame, ctrl: Controls) -> Result<Vec<u8>> {
		f.header.sequence = self.sequence.checked_add(1).ok_or_else(|| invalid("sequence exhausted"))?;
		f.header.stream_id.clone_from(&self.stream);
		f.sender_id = Some(self.sender.clone());
		f.subject.clone_from(&self.subject);
		Ok(encode_live(&LiveFrame::new(f, ctrl).map_err(invalid)?))
	}
	pub fn send(&mut self, f: UNMotionFrame, ctrl: Controls) -> Result<u64> {
		if f.subject != self.subject {
			return Err(invalid("wrong actor"));
		}
		if self.voice_only && !voice_packet(&f, &ctrl) {
			return Err(invalid("dedicated voice input required"));
		}
		let released = ctrl.release.as_slice() == [Channel::Voice];
		let data = self.encode(f, ctrl)?;
		if self.voice_only {
			if released {
				self.feed.release(data)?;
			} else {
				self.feed.frame(data)?;
			}
		} else {
			self.feed.event(data)?;
		}
		self.sequence += 1;
		Ok(self.sequence)
	}
	pub fn release(&mut self, channels: &[Channel]) -> Result<u64> {
		if channels.is_empty() || channels.contains(&Channel::Unknown) {
			return Err(invalid("missing channel"));
		}
		let mut f = UNMotionFrame::new(0);
		f.subject.clone_from(&self.subject);
		self.send(
			f,
			Controls {
				release: channels.into(),
				lost: vec![],
			},
		)
	}
}

fn voice_packet(f: &UNMotionFrame, ctrl: &Controls) -> bool {
	f.face.is_none()
		&& f.body.is_none()
		&& f.eyes.is_none()
		&& f.left_hand.is_none()
		&& f.right_hand.is_none()
		&& f.signals.is_empty()
		&& f.parts == motion::Parts::default()
		&& ctrl.lost.is_empty()
		&& match ctrl.release.as_slice() {
			[Channel::Voice] => f.mouth.is_none(),
			[] => f.mouth.as_ref().is_some_and(|m| m.origin == motion::MouthOrigin::Voice),
			_ => false,
		}
}
#[derive(Debug)]
pub enum Change {
	Connected,
	Disconnected,
	Retrying(io::Error),
	Motion(Report),
}
#[derive(Default)]
struct Generation {
	last: u64,
	open: bool,
}
pub struct Inbox {
	state: Receiver,
	connections: HashMap<String, Generation>,
}
impl Inbox {
	pub fn new(subject: Subject, routes: &[(&str, &[Channel])]) -> Result<Self> {
		let mut state = Receiver::new(256);
		let mut connections = HashMap::new();
		for &(key, channels) in routes {
			if channels.is_empty() || connections.insert(key.to_owned(), Generation::default()).is_some() {
				return Err(invalid("empty or duplicate binding"));
			}
			state.allow(key, subject.clone(), channels).map_err(invalid)?;
		}
		Ok(Self { state, connections })
	}
	pub fn state(&self) -> &Receiver {
		&self.state
	}
	pub fn tick(&mut self, ns: u64) -> Result<()> {
		self.state.advance(ns).map_err(|_| invalid("clock regressed"))
	}
	/// Feed updates in order from a single long-lived Follow per binding.
	pub fn update(&mut self, route: &str, ns: u64, update: link::Update) -> Result<Change> {
		self.update_with(route, ns, update, |_, _| {})
	}
	pub fn update_with(
		&mut self,
		route: &str,
		ns: u64,
		update: link::Update,
		on_motion: impl FnOnce(&Report, &UNMotionFrame),
	) -> Result<Change> {
		let gen_state = self.connections.get_mut(route).ok_or_else(|| invalid("unknown route"))?;
		match update {
			link::Update::Connected { epoch } if epoch > gen_state.last => {
				self.state.advance(ns).map_err(|_| invalid("clock regressed"))?;
				self.state.reset_route(route);
				*gen_state = Generation { last: epoch, open: true };
				Ok(Change::Connected)
			}
			link::Update::Disconnected { epoch, .. } if gen_state.open && epoch == gen_state.last => {
				self.state.advance(ns).map_err(|_| invalid("clock regressed"))?;
				self.state.reset_route(route);
				gen_state.open = false;
				Ok(Change::Disconnected)
			}
			link::Update::Disconnected { epoch, error } if !gen_state.open && epoch == gen_state.last => Ok(Change::Retrying(error)),
			link::Update::Received { epoch, message } if gen_state.open && epoch == gen_state.last => {
				let packet = decode_live(&message.data).map_err(|_| invalid("invalid live frame"))?;
				let dedicated = voice_packet(packet.frame(), packet.controls());
				match message.kind {
					link::Kind::Event => {}
					link::Kind::Release if dedicated && !packet.controls().release.is_empty() => {}
					link::Kind::Frame if dedicated && packet.controls().release.is_empty() => {}
					_ => return Err(invalid("wrong delivery class")),
				}
				let report = self
					.state
					.receive(ns, route, &packet)
					.map_err(|e| invalid(&format!("motion rejected: {e:?}")))?;
				on_motion(&report, packet.frame());
				Ok(Change::Motion(report))
			}
			_ => Err(invalid("stale connection generation")),
		}
	}
}
