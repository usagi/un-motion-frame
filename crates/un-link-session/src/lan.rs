//! Only explicitly paired motion streams may cross the LAN.
use super::{Result, invalid};
use std::{
	io,
	net::{IpAddr, SocketAddr, UdpSocket},
	time::Duration,
};
pub use un_link::lan::Code;
pub const DEFAULT_LAN_PORT: u16 = 47447;
#[derive(Clone)]
pub struct Pass {
	pub(crate) credentials: un_link::lan::Credentials,
	here: Vec<IpAddr>,
}
impl std::fmt::Debug for Pass {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str("Pass(***)")
	}
}
impl Pass {
	pub fn new(code: &Code) -> Result<Self> {
		Ok(Self {
			credentials: un_link::lan::Credentials::new(code)?,
			here: here()?,
		})
	}
	pub fn is_stale(&self) -> Result<bool> {
		Ok(self.here != here()?)
	}
}
pub(crate) fn here() -> Result<Vec<IpAddr>> {
	let mut ips = if_addrs::get_if_addrs()?.into_iter().map(|i| i.ip()).collect::<Vec<_>>();
	ips.sort();
	ips.dedup();
	Ok(ips)
}
pub fn free_address(ip: IpAddr) -> Option<SocketAddr> {
	(DEFAULT_LAN_PORT..DEFAULT_LAN_PORT + 16)
		.map(|p| SocketAddr::new(ip, p))
		.find(|a| UdpSocket::bind(a).is_ok())
}
pub fn listen_at(address: SocketAddr, name: &str) -> String {
	format!("quic/{address}?{}", name.trim())
}
pub fn connect_to(address: SocketAddr) -> String {
	format!("quic/{address}")
}
pub(crate) fn endpoint(s: &str) -> Result<(SocketAddr, &str)> {
	let uri = s
		.strip_prefix("quic/")
		.ok_or_else(|| invalid("legacy TCP requires migration to paired UNLink QUIC"))?;
	let (addr, name) = uri.split_once('?').unwrap_or((uri, ""));
	Ok((addr.parse().map_err(invalid)?, name))
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
	pub name: Option<String>,
	pub addresses: Vec<SocketAddr>,
}
fn run<T: Send>(job: impl Future<Output = T> + Send) -> Result<T> {
	std::thread::scope(|scope| {
		scope
			.spawn(|| Ok(tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(job)))
			.join()
			.map_err(|_| io::Error::other("UNLink worker failed"))?
	})
}
pub fn find(wait: Duration) -> Result<Vec<Found>> {
	let ips = here()?;
	run(async move {
		let mut jobs = tokio::task::JoinSet::new();
		for ip in ips {
			if let IpAddr::V4(ip) = ip
				&& !ip.is_loopback()
			{
				jobs.spawn(un_link::discovery::browse_v4(ip, wait));
			}
		}
		let mut found = Vec::new();
		let mut error = None;
		while let Some(r) = jobs.join_next().await {
			match r.map_err(io::Error::other)? {
				Ok(items) => {
					for c in items {
						if c.instance.starts_with("unmf-") {
							found.push(Found {
								name: Some(c.label),
								addresses: c.addresses,
							})
						}
					}
				}
				Err(e) => error = Some(e),
			}
		}
		if found.is_empty()
			&& let Some(e) = error
		{
			return Err(e);
		}
		found.sort_by_key(|entry| entry.addresses.first().map(|a| a.port()));
		Ok(found)
	})?
}
#[derive(Debug)]
pub enum Trouble {
	Refused,
	Moved,
	NoAnswer,
	Other(io::Error),
}
impl std::fmt::Display for Trouble {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "UNLink connection failed: {self:?}")
	}
}
impl std::error::Error for Trouble {}
pub fn check(pass: &Pass, address: SocketAddr, wait: Duration) -> std::result::Result<(), Trouble> {
	run(async { pass.credentials.subscribe(address, super::runtime::TOPIC, wait).await.map(drop) })
		.map_err(Trouble::Other)?
		.map_err(|e| match e.kind() {
			io::ErrorKind::PermissionDenied | io::ErrorKind::ConnectionAborted | io::ErrorKind::ConnectionReset => Trouble::Refused,
			io::ErrorKind::TimedOut => Trouble::NoAnswer,
			_ if matches!(
				e.get_ref().and_then(|cause| cause.downcast_ref::<quinn::ConnectionError>()),
				Some(quinn::ConnectionError::TransportError(_))
			) =>
			{
				Trouble::Refused
			}
			_ => Trouble::Other(e),
		})
}
impl From<io::Error> for Trouble {
	fn from(error: io::Error) -> Self {
		Self::Other(error)
	}
}
