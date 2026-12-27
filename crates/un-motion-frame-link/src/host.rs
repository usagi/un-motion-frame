//! Blocking product hosts. No sockets or worker threads until a route is explicitly selected.
use super::{Result, invalid, link};
use std::{io, sync::mpsc, thread, time::Instant};
use tokio::{runtime, sync::oneshot};

/// Per-user opt-in. Never resolve against a working directory.
pub fn route_file() -> Option<std::path::PathBuf> {
	#[cfg(windows)]
	let root = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
	#[cfg(not(windows))]
	let root = std::env::var_os("XDG_CONFIG_HOME")
		.map(std::path::PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
	root.filter(|p| p.is_absolute()).map(|p| p.join("UNLink").join("routes-v1.json"))
}

pub struct Local {
	pub endpoint: String,
	pub subject: Option<String>,
}
impl Local {
	pub fn configured(key: &str) -> Result<Option<Self>> {
		// A profile group opts into typed local streams together. Otherwise
		// keep its existing subscription semantics on the UNLink session bus.
		let text = if let Some(s) = std::env::var_os("UNLINK_LOCAL_ROUTES") {
			s.into_string().map_err(|_| invalid("non Unicode route map"))?
		} else {
			let Some(path) = route_file() else { return Ok(None) };
			match std::fs::read_to_string(path) {
				Ok(s) => s,
				Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
				Err(e) => return Err(e),
			}
		};
		let routes: serde_json::Value = serde_json::from_str(&text)?;
		let row = routes
			.as_object()
			.ok_or_else(|| invalid("expected route map"))?
			.get(key.trim_end_matches('/'));
		let Some(row) = row else { return Ok(None) };
		let endpoint = row["endpoint"]
			.as_str()
			.filter(|v| !v.is_empty())
			.ok_or_else(|| invalid("missing endpoint"))?
			.into();
		let subject = row
			.get("subject_id")
			.map(|v| {
				v.as_str()
					.filter(|s| !s.trim().is_empty())
					.map(str::to_owned)
					.ok_or_else(|| invalid("missing subject"))
			})
			.transpose()?;
		Ok(Some(Self { endpoint, subject }))
	}
	pub fn serve(self, routes: link::Routes) -> Result<Worker> {
		let (tx, rx) = mpsc::sync_channel(1);
		let job = Worker::start(move |quit| async move {
			match link::local::serve(&self.endpoint, routes) {
				Ok(s) => {
					let _ = tx.send(Ok(()));
					let _ = quit.await;
					if let Err(e) = s.shutdown().await {
						eprintln!("UNLink shutdown: {e}")
					}
				}
				Err(e) => {
					let _ = tx.send(Err(e));
				}
			}
		})?;
		rx.recv().map_err(|_| io::ErrorKind::BrokenPipe)??;
		Ok(job)
	}
	pub fn subscribe(self, key: &str) -> Result<Reader> {
		let mut follow = link::Follow::new(link::Target::Local(self.endpoint), key.trim_end_matches('/'))?;
		let (tx, rx) = mpsc::sync_channel(64);
		let worker = Worker::start(move |mut quit| async move {
			loop {
				tokio::select! {biased;
				 _=&mut quit=>break,
				 event=follow.next_update()=>if tx.send((Instant::now(),event)).is_err(){break}
				}
			}
		})?;
		Ok(Reader { rx, _worker: worker })
	}
}
pub struct Worker {
	quit: Option<oneshot::Sender<()>>,
	thread: Option<thread::JoinHandle<()>>,
}
impl Worker {
	fn start<F, Fut>(run: F) -> Result<Self>
	where
		F: FnOnce(oneshot::Receiver<()>) -> Fut + Send + 'static,
		Fut: std::future::Future<Output = ()>,
	{
		let rt = runtime::Builder::new_current_thread().enable_all().build()?;
		let (tx, rx) = oneshot::channel();
		let handle = thread::Builder::new()
			.name("un-link-local".into())
			.spawn(move || rt.block_on(run(rx)))?;
		Ok(Self {
			quit: Some(tx),
			thread: Some(handle),
		})
	}
}
impl Drop for Worker {
	fn drop(&mut self) {
		self.quit.take();
		if let Some(job) = self.thread.take()
			&& job.join().is_err()
		{
			eprintln!("UNLink worker panicked")
		}
	}
}
/// rx must drop before joining a producer blocked by backpressure.
pub struct Reader {
	rx: mpsc::Receiver<(Instant, link::Update)>,
	_worker: Worker,
}
impl Reader {
	pub fn poll(&self) -> Result<Option<(Instant, link::Update)>> {
		match self.rx.try_recv() {
			Ok(v) => Ok(Some(v)),
			Err(mpsc::TryRecvError::Empty) => Ok(None),
			Err(_) => Err(io::ErrorKind::BrokenPipe.into()),
		}
	}
}
