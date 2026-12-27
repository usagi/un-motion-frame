use super::{Inner, Result, Session, invalid, lan, local::*};
use std::{
	io,
	sync::{Arc, Weak, mpsc},
	thread,
	time::Duration,
};
use tokio::{sync::oneshot, task::JoinSet};
use un_link::{Kind, Routes, Server, Target};
pub(crate) const TOPIC: &str = "unmf/2/session";
type Outbound = (un_link::Bytes, bool);
pub(crate) struct Worker {
	outbound: tokio::sync::mpsc::Sender<Outbound>,
	stop: Option<oneshot::Sender<()>>,
	thread: Option<thread::JoinHandle<()>>,
}
impl Worker {
	pub(super) fn send(&self, data: un_link::Bytes, motion: bool) -> Result<()> {
		self.outbound.try_send((data, motion)).map_err(|err| match err {
			tokio::sync::mpsc::error::TrySendError::Full(_) => io::ErrorKind::WouldBlock.into(),
			tokio::sync::mpsc::error::TrySendError::Closed(_) => io::ErrorKind::BrokenPipe.into(),
		})
	}
}
// UNLink disconnects lagging event subscribers. Coalesce bursts on the session
// worker; never sleep on the caller's capture, UI or rendering thread.
async fn forward(
	mut rx: tokio::sync::mpsc::Receiver<Outbound>,
	mut quit: oneshot::Receiver<()>,
	local: un_link::Feed,
	network: Option<un_link::Feed>,
) {
	let mut batch = Vec::with_capacity(64);
	let mut closing = false;
	loop {
		tokio::select! {
			_=&mut quit,if !closing=>{rx.close();closing=true;continue},
			n=rx.recv_many(&mut batch,64)=>if n==0{break}
		}
		for (feed, external) in std::iter::once((&local, false)).chain(network.as_ref().map(|f| (f, true))) {
			let mut bytes = Vec::new();
			for (packet, motion) in &batch {
				if external && !motion {
					continue;
				}
				if bytes.len() + 4 + packet.len() > 1048576 {
					if let Err(e) = feed.event(std::mem::take(&mut bytes)) {
						eprintln!("UNLink send: {e}")
					}
					tokio::task::yield_now().await;
				}
				bytes.extend((packet.len() as u32).to_be_bytes());
				bytes.extend(packet);
			}
			if !bytes.is_empty()
				&& let Err(e) = feed.event(bytes)
			{
				eprintln!("UNLink send: {e}")
			}
		}
		batch.clear();
		tokio::task::yield_now().await;
	}
}
fn receive(inner: &Arc<Inner>, mut data: un_link::Bytes, network: bool) {
	while data.len() >= 4 {
		let n = u32::from_be_bytes(data[..4].try_into().unwrap()) as usize;
		data = data.slice(4..);
		if n > data.len() {
			return;
		}
		inner.dispatch(data.split_to(n), network);
	}
}
impl Drop for Worker {
	fn drop(&mut self) {
		self.stop.take();
		if let Some(job) = self.thread.take()
			&& job.thread().id() != thread::current().id()
		{
			let _ = job.join();
		}
	}
}
pub(crate) fn start(places: Vec<Place>, role: Role, lan: Lan) -> Result<Opened> {
	let (tx, rx) = mpsc::sync_channel(1);
	let (stop, quit) = oneshot::channel();
	use ring::rand::SecureRandom;
	let mut bytes = [0; 16];
	ring::rand::SystemRandom::new()
		.fill(&mut bytes)
		.map_err(|_| io::Error::other("cannot allocate session id"))?;
	let inner = Arc::new(Inner {
		id: u128::from_be_bytes(bytes),
		..Default::default()
	});
	inner.announce();
	inner.network.state(serde_json::to_vec(&(inner.id, Vec::<String>::new()))?)?;
	let weak = Arc::downgrade(&inner);
	let (outbound, rxout) = tokio::sync::mpsc::channel(64);
	let local = inner.local.clone();
	let network = (!lan.listen.is_empty()).then(|| inner.network.clone());
	let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
	let job = thread::Builder::new().name("un-link-session".into()).spawn(move || {
		rt.block_on(async move {
			let setup = match setup(&weak, places, role, lan) {
				Ok(setup) => setup,
				Err(e) => {
					let _ = tx.send(Err(e));
					return;
				}
			};
			let _ = tx.send(Ok(setup.seat));
			forward(rxout, quit, local, network).await;
			setup.stop().await;
		})
	})?;
	*inner.worker.lock().unwrap() = Some(Worker {
		outbound,
		stop: Some(stop),
		thread: Some(job),
	});
	let seat = rx.recv().map_err(io::Error::other)??;
	Ok(Opened {
		session: Session(inner),
		seat,
		refused: None,
	})
}
#[derive(Default)]
struct Setup {
	seat: Option<u16>,
	servers: Vec<Server>,
	jobs: JoinSet<()>,
	ads: Vec<un_link::discovery::Discovery>,
}
impl Setup {
	async fn stop(mut self) {
		self.jobs.shutdown().await;
		for server in self.servers {
			if let Err(e) = server.shutdown().await {
				eprintln!("UNLink shutdown: {e}")
			}
		}
	}
}
fn setup(weak: &Weak<Inner>, places: Vec<Place>, role: Role, lan: Lan) -> Result<Setup> {
	let inner = weak.upgrade().ok_or(io::ErrorKind::NotConnected)?;
	let mut setup = Setup::default();
	let mut routes = Routes::default();
	routes.expose(TOPIC, &inner.local, None)?;
	let receiver = role == Role::Receiver;
	for place in places {
		let mut own = None;
		let mut last = None;
		let count = if receiver { SEATS } else { place.seats };
		for slot in 0..count {
			let endpoint = place.endpoint(receiver, slot);
			match un_link::local::serve(&endpoint, routes.clone()) {
				Ok(server) => {
					setup.servers.push(server);
					own = Some(endpoint);
					if !receiver {
						setup.seat = Some(slot)
					}
					break;
				}
				Err(e) => last = Some(e),
			}
		}
		if own.is_none()
			&& (receiver
				|| last
					.as_ref()
					.is_some_and(|e| e.kind() != io::ErrorKind::AddrInUse && e.raw_os_error() != Some(5)))
		{
			return Err(last.unwrap_or_else(|| io::ErrorKind::AddrInUse.into()));
		}
		for (is_receiver, count) in [(false, place.seats), (true, if receiver { 0 } else { SEATS })] {
			for slot in 0..count {
				let key = place.endpoint(is_receiver, slot);
				if Some(&key) != own.as_ref() {
					setup.jobs.spawn(read(weak.clone(), key.clone(), Target::Local(key)));
				}
			}
		}
	}
	if lan.discover {
		return Err(invalid("legacy automatic network connections are disabled"));
	}
	if !lan.listen.is_empty() || !lan.connect.is_empty() {
		let creds = Arc::new(
			lan.pass
				.ok_or_else(|| invalid("explicit network endpoint requires an UNLink pairing code"))?
				.credentials,
		);
		let mut motion = Routes::default();
		motion.expose(TOPIC, &inner.network, None)?;
		for endpoint in &lan.listen {
			let (addr, label) = lan::endpoint(endpoint)?;
			let (bound, server) = creds.serve(addr, motion.clone())?;
			setup.servers.push(server);
			if lan.announce {
				for ip in lan::here()?
					.into_iter()
					.filter(|ip| ip.is_ipv4() && !ip.is_loopback() && (bound.ip().is_unspecified() || bound.ip() == *ip))
				{
					let mut service = un_link::discovery::Discovery::on(ip)?;
					let name = format!("unmf-{}-{}", std::process::id(), bound.port());
					service.advertise(&name, if label.is_empty() { "UNMotion" } else { label }, bound.port())?;
					setup.ads.push(service);
				}
			}
		}
		for endpoint in &lan.connect {
			let (addr, _) = lan::endpoint(endpoint)?;
			setup
				.jobs
				.spawn(read(weak.clone(), endpoint.clone(), Target::Quic(addr, creds.clone())));
		}
	}
	Ok(setup)
}
async fn read(bus: Weak<Inner>, key: String, target: Target) {
	loop {
		let (sub, network) = match &target {
			Target::Local(name) => (un_link::local::subscribe(name, TOPIC, Duration::from_millis(180)).await, false),
			Target::Quic(addr, credentials) => (credentials.subscribe(*addr, TOPIC, Duration::from_secs(3)).await, true),
		};
		if let Ok(mut sub) = sub {
			while let Ok(msg) = sub.recv().await {
				let Some(inner) = bus.upgrade() else { return };
				match msg.kind {
					Kind::State => {
						if let Ok((id, keys)) = serde_json::from_slice::<(u128, Vec<String>)>(&msg.data) {
							inner
								.peers
								.lock()
								.unwrap()
								.insert(key.clone(), (id, if network { Vec::new() } else { keys }));
						}
					}
					Kind::Event if !network => receive(&inner, msg.data, false),
					Kind::Event if network => {
						let local_copy = {
							let peers = inner.peers.lock().unwrap();
							peers
								.get(&key)
								.is_some_and(|(id, _)| peers.iter().any(|(k, (other, _))| !k.starts_with("quic/") && id == other))
						};
						if !local_copy {
							receive(&inner, msg.data, true)
						}
					}
					_ => break,
				}
			}
			if let Some(inner) = bus.upgrade() {
				inner.peers.lock().unwrap().remove(&key);
			}
		}
		tokio::time::sleep(Duration::from_millis(120)).await;
	}
}
