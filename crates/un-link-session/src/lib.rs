//! UN application status, control and query messages over UNLink.
//! Local peers have independent inboxes. External inputs never reach control handlers.
use std::{
	borrow::Cow,
	collections::HashMap,
	future::{Ready, ready},
	io,
	sync::{
		Arc, Mutex, Weak,
		atomic::{AtomicU64, Ordering},
	},
	time::{Duration, Instant},
};
use un_link::{Bytes, Feed};
pub mod lan;
pub mod local;
mod runtime;
use runtime::Worker;
type Result<T> = io::Result<T>;
fn invalid(s: impl ToString) -> io::Error {
	io::Error::new(io::ErrorKind::InvalidInput, s.to_string())
}
pub trait Wait {
	type Output;
	fn wait(self) -> Self::Output;
}
impl<T> Wait for Ready<T> {
	type Output = T;
	fn wait(self) -> T {
		self.into_inner()
	}
}
pub fn validate_key(key: &str) -> Result<()> {
	if key.len() > 1024
		|| key
			.split('/')
			.any(|p| p.is_empty() || p == "." || p == ".." || p.contains(['*', '#', '?', '$']) || p.chars().any(char::is_control))
	{
		return Err(invalid("invalid UNLink key"));
	}
	Ok(())
}
fn matches(pattern: &str, key: &str) -> bool {
	let mut keys = key.split('/');
	for part in pattern.split('/') {
		if part == "**" {
			return true;
		}
		let Some(k) = keys.next() else { return false };
		if part != "*" && part != k {
			return false;
		}
	}
	keys.next().is_none()
}

#[derive(Clone, Debug)]
pub struct Payload(Bytes);
impl Payload {
	pub fn to_bytes(&self) -> Cow<'_, [u8]> {
		Cow::Borrowed(&self.0)
	}
	pub fn try_to_string(&self) -> Result<Cow<'_, str>> {
		std::str::from_utf8(&self.0).map(Cow::Borrowed).map_err(invalid)
	}
}
#[derive(Clone, Debug)]
pub struct Sample {
	key: String,
	data: Payload,
}
impl Sample {
	pub fn key_expr(&self) -> &String {
		&self.key
	}
	pub fn payload(&self) -> &Payload {
		&self.data
	}
}
pub struct Query {
	session: Weak<Inner>,
	id: u64,
	key: String,
}
impl Query {
	pub fn reply(&self, key: impl AsRef<str>, payload: impl AsRef<[u8]>) -> Ready<Result<()>> {
		ready((|| {
			let session = self.session.upgrade().ok_or(io::ErrorKind::NotConnected)?;
			if !matches(&self.key, key.as_ref()) {
				return Err(invalid("unexpected reply key"));
			}
			session.send(REPLY, self.id, key.as_ref(), payload.as_ref(), false)
		})())
	}
}
pub struct Reply(Sample);
impl Reply {
	pub fn result(&self) -> Result<&Sample> {
		Ok(&self.0)
	}
}

pub struct Receiver<T> {
	rx: flume::Receiver<T>,
	_registration: Registration,
	deadline: Option<Instant>,
}
impl<T> Receiver<T> {
	pub fn recv(&self) -> Result<T> {
		self.rx.recv().map_err(io::Error::other)
	}
	pub fn try_recv(&self) -> Result<Option<T>> {
		match self.rx.try_recv() {
			Ok(m) => Ok(Some(m)),
			Err(flume::TryRecvError::Empty) => Ok(None),
			Err(e) => Err(io::Error::other(e)),
		}
	}
	pub fn recv_timeout(&self, wait: Duration) -> Result<Option<T>> {
		match self.rx.recv_timeout(wait) {
			Ok(m) => Ok(Some(m)),
			Err(flume::RecvTimeoutError::Timeout) => Ok(None),
			Err(e) => Err(io::Error::other(e)),
		}
	}
	pub async fn recv_async(&self) -> Result<T> {
		let recv = self.rx.recv_async();
		match self.deadline {
			Some(at) => tokio::time::timeout_at(at.into(), recv).await?,
			None => recv.await,
		}
		.map_err(io::Error::other)
	}
}
enum Sink {
	Sample(flume::Sender<Sample>),
	Callback(Box<dyn Fn(Sample) + Send + Sync>),
	Query(flume::Sender<Query>),
	Reply(flume::Sender<Reply>),
}
struct Listener {
	pattern: String,
	sink: Sink,
}
pub struct Registration {
	session: Session,
	id: u64,
}
impl Drop for Registration {
	fn drop(&mut self) {
		self.session.0.listeners.lock().unwrap().remove(&self.id);
		self.session.0.announce();
	}
}
const DATA: u8 = 1;
const QUERY: u8 = 2;
const REPLY: u8 = 3;
#[derive(Default)]
struct Inner {
	id: u128,
	listeners: Mutex<HashMap<u64, Arc<Listener>>>,
	peers: Mutex<HashMap<String, (u128, Vec<String>)>>,
	local: Feed,
	network: Feed,
	worker: Mutex<Option<Worker>>,
}
impl Inner {
	fn announce(&self) {
		let map = self.listeners.lock().unwrap();
		let keys: Vec<_> = map
			.values()
			.filter(|l| !matches!(l.sink, Sink::Reply(_)))
			.map(|l| &l.pattern)
			.collect();
		if let Ok(bytes) = serde_json::to_vec(&(self.id, keys)) {
			let _ = self.local.state(bytes);
		}
	}
	fn send(self: &Arc<Self>, kind: u8, id: u64, key: &str, data: &[u8], motion: bool) -> Result<()> {
		if kind != QUERY {
			validate_key(key)?;
		}
		if key.is_empty() || key.len() > 1024 || data.len() + key.len() + 15 > 1048576 {
			return Err(invalid("invalid key or message too large"));
		}
		let mut b = Vec::with_capacity(11 + key.len() + data.len());
		b.push(kind);
		b.extend(id.to_be_bytes());
		b.extend((key.len() as u16).to_be_bytes());
		b.extend(key.as_bytes());
		b.extend(data);
		let packet = Bytes::from(b);
		self.worker
			.lock()
			.unwrap()
			.as_ref()
			.ok_or(io::ErrorKind::NotConnected)?
			.send(packet.clone(), motion)?;
		self.dispatch(packet, false);
		Ok(())
	}
	fn dispatch(self: &Arc<Self>, b: Bytes, network: bool) {
		if b.len() < 11 {
			return;
		}
		let kind = b[0];
		if network && kind != DATA {
			return;
		}
		let id = u64::from_be_bytes(b[1..9].try_into().unwrap());
		let end = 11 + u16::from_be_bytes([b[9], b[10]]) as usize;
		if end > b.len() {
			return;
		}
		let Ok(key) = std::str::from_utf8(&b[11..end]) else { return };
		let sample = || Sample {
			key: key.into(),
			data: Payload(b.slice(end..)),
		};
		let listeners: Vec<_> = self
			.listeners
			.lock()
			.unwrap()
			.iter()
			.filter(|(n, l)| {
				(!network || matches!(l.sink, Sink::Callback(_)))
					&& match kind {
						REPLY => **n == id && matches(&l.pattern, key),
						QUERY => matches(key, &l.pattern) || matches(&l.pattern, key),
						DATA => matches(&l.pattern, key),
						_ => false,
					}
			})
			.map(|(n, l)| (*n, l.clone()))
			.collect();
		for (n, l) in listeners {
			let ok = match (&l.sink, kind) {
				(Sink::Sample(tx), DATA) => tx.try_send(sample()).is_ok(),
				(Sink::Callback(cb), DATA) => {
					cb(sample());
					true
				}
				(Sink::Query(tx), QUERY) => tx
					.try_send(Query {
						session: Arc::downgrade(self),
						id,
						key: key.into(),
					})
					.is_ok(),
				(Sink::Reply(tx), REPLY) => tx.try_send(Reply(sample())).is_ok(),
				_ => true,
			};
			if !ok {
				self.listeners.lock().unwrap().remove(&n);
				self.announce();
			}
		}
	}
}
#[derive(Clone)]
pub struct Session(Arc<Inner>);
impl std::fmt::Debug for Session {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str("UNLink session")
	}
}
static NEXT: AtomicU64 = AtomicU64::new(1);
impl Session {
	pub fn id(&self) -> u128 {
		self.0.id
	}
	pub fn peers(&self) -> std::collections::HashSet<u128> {
		self.0.peers.lock().unwrap().values().map(|p| p.0).collect()
	}

	fn register(&self, key: &str, sink: Sink) -> Result<Registration> {
		if key.is_empty() || key.len() > 1024 || key.contains('\0') {
			return Err(invalid("invalid subscription"));
		}
		let id = (u64::from(std::process::id()) << 32) | NEXT.fetch_add(1, Ordering::Relaxed);
		self.0
			.listeners
			.lock()
			.unwrap()
			.insert(id, Arc::new(Listener { pattern: key.into(), sink }));
		self.0.announce();
		Ok(Registration { session: self.clone(), id })
	}
	fn listen<T>(&self, key: &str, sink: impl FnOnce(flume::Sender<T>) -> Sink) -> Result<Receiver<T>> {
		let (tx, rx) = flume::bounded(64);
		Ok(Receiver {
			rx,
			_registration: self.register(key, sink(tx))?,
			deadline: None,
		})
	}
	pub fn put(&self, key: impl AsRef<str>, payload: impl AsRef<[u8]>) -> Ready<Result<()>> {
		ready(self.0.send(DATA, 0, key.as_ref(), payload.as_ref(), false))
	}
	pub fn motion(&self, key: &str, data: &[u8]) -> Result<()> {
		self.0.send(DATA, 0, key, data, true)
	}
	pub fn declare_subscriber(&self, key: impl AsRef<str>) -> Ready<Result<Receiver<Sample>>> {
		ready(self.listen(key.as_ref(), Sink::Sample))
	}
	pub fn on_motion(&self, key: &str, cb: impl Fn(Sample) + Send + Sync + 'static) -> Result<Registration> {
		self.register(key, Sink::Callback(Box::new(cb)))
	}
	pub fn declare_queryable(&self, key: impl AsRef<str>) -> Ready<Result<Receiver<Query>>> {
		ready(self.listen(key.as_ref(), Sink::Query))
	}
	pub fn declare_publisher(&self, key: impl AsRef<str>) -> Ready<Result<Publisher>> {
		ready(validate_key(key.as_ref()).map(|()| Publisher(self.clone(), key.as_ref().into())))
	}
	pub fn query(&self, key: &str, wait: Duration) -> Result<Receiver<Reply>> {
		let mut replies = self.listen(key, Sink::Reply)?;
		replies.deadline = Some(Instant::now() + wait);
		self.0.send(QUERY, replies._registration.id, key, &[], false)?;
		Ok(replies)
	}
	pub fn close(&self) -> Ready<Result<()>> {
		let task = self.0.worker.lock().unwrap().take();
		drop(task);
		self.0.listeners.lock().unwrap().clear();
		ready(Ok(()))
	}
}
pub struct Publisher(Session, String);
pub struct Match(bool);
impl Match {
	pub fn matching(&self) -> bool {
		self.0
	}
}
impl Publisher {
	pub fn matching_status(&self) -> Ready<Result<Match>> {
		let inner = &self.0.0;
		let here = inner
			.listeners
			.lock()
			.unwrap()
			.values()
			.any(|s| matches!(s.sink, Sink::Sample(_) | Sink::Callback(_)) && matches(&s.pattern, &self.1));
		ready(Ok(Match(
			here || inner
				.peers
				.lock()
				.unwrap()
				.values()
				.flat_map(|(_, keys)| keys)
				.any(|s| matches(s, &self.1)),
		)))
	}
	pub fn put(&self, data: impl AsRef<[u8]>) -> Ready<Result<()>> {
		self.0.put(&self.1, data)
	}
}
pub fn open() -> Ready<Result<Session>> {
	ready(local::open(local::Role::Sender, None).map(|o| o.session))
}

/// Private local session for probes that must never join the shared product bus.
pub fn isolated() -> Result<Session> {
	let place = local::Place::new(format!("probe-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)), 1)?;
	Ok(local::open_in(&place, &[], local::Role::Sender, None)?.session)
}

#[cfg(test)]
mod tests {
	use super::*;
	use local::{Place, Role, open_in};
	#[test]
	fn round_trip_query_and_matching() {
		let place = Place::new(format!("query-{}", std::process::id()), 2).unwrap();
		let a = open_in(&place, &[], Role::Sender, None).unwrap().session;
		let b = open_in(&place, &[], Role::Sender, None).unwrap().session;
		let req = b.declare_queryable("status/42").wait().unwrap();
		let stream = b.declare_subscriber("ui/*").wait().unwrap();
		let ready = a.declare_publisher("ui/start").wait().unwrap();
		let end = Instant::now() + Duration::from_secs(5);
		while !ready.matching_status().wait().unwrap().matching() || b.peers().is_empty() {
			assert!(Instant::now() < end);
			std::thread::sleep(Duration::from_millis(20));
		}
		ready.put("start").wait().unwrap();
		assert_eq!(
			stream
				.recv_timeout(Duration::from_secs(2))
				.unwrap()
				.unwrap()
				.payload()
				.to_bytes()
				.as_ref(),
			b"start"
		);
		let wait = Duration::from_secs(2);
		let replies = a.query("status/*", wait).unwrap();
		let q = req.recv_timeout(wait).unwrap().unwrap();
		q.reply("status/42", "online").wait().unwrap();
		assert_eq!(
			replies
				.recv_timeout(wait)
				.unwrap()
				.unwrap()
				.result()
				.unwrap()
				.payload()
				.to_bytes()
				.as_ref(),
			b"online"
		);
	}
}
