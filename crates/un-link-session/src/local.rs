//! Local U.N. rendezvous. Stable numbered seats, no IP port.
use super::{Result, Session, invalid, runtime};
use crate::lan::Pass;
pub const SEATS: u16 = 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
	Sender,
	Receiver,
}
#[derive(Clone, Debug, Default)]
pub struct Lan {
	pub pass: Option<Pass>,
	pub listen: Vec<String>,
	pub connect: Vec<String>,
	pub announce: bool,
	pub discover: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
	pub(crate) name: String,
	pub(crate) seats: u16,
}
impl Place {
	pub fn new(name: impl Into<String>, seats: u16) -> Result<Self> {
		let name = name.into();
		if name.is_empty()
			|| name.len() > 200
			|| seats == 0
			|| seats > 64
			|| !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
		{
			return Err(invalid("invalid UNLink place"));
		}
		Ok(Self { name, seats })
	}
	pub fn shared() -> Self {
		Self {
			name: "USAGI.NETWORK.un-link".into(),
			seats: SEATS,
		}
	}
	pub fn is_shared(&self) -> bool {
		self == &Self::shared()
	}
	pub(crate) fn endpoint(&self, receiver: bool, seat: u16) -> String {
		let hash = ring::digest::digest(&ring::digest::SHA256, self.name.as_bytes());
		let prefix = hash.as_ref()[..12].iter().map(|b| format!("{b:02x}")).collect::<String>();
		format!("bus-{prefix}-{}-{seat}", if receiver { "r" } else { "s" })
	}
}
pub struct Opened {
	pub session: Session,
	pub seat: Option<u16>,
	pub refused: Option<std::io::Error>,
}
pub fn open(role: Role, lan: Option<&Lan>) -> Result<Opened> {
	open_in(&Place::shared(), &[], role, lan)
}
pub fn open_in(place: &Place, others: &[Place], role: Role, lan: Option<&Lan>) -> Result<Opened> {
	let places = std::iter::once(place).chain(others).cloned().collect();
	runtime::start(places, role, lan.cloned().unwrap_or_default())
}
pub fn open_lan(lan: &Lan) -> Result<Session> {
	if lan.connect.is_empty() && lan.listen.is_empty() {
		return Err(invalid("missing authenticated endpoint"));
	}
	runtime::start(vec![], Role::Receiver, lan.clone()).map(|s| s.session)
}
