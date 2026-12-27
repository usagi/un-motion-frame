#![cfg(feature = "local-pipe")]
//! 別々のプロセスで落ち合えることを確かめる。

use std::{
	io::{BufRead, BufReader, Write},
	process::{Child, Command, Stdio},
	time::{Duration, Instant},
};
use un_link_session::{Session, Wait as _};
use un_motion_frame_zenoh::local::{Opened, Place, Role, open_in};

fn space(name: &str) -> String {
	format!("un-link-test-{}-{name}", std::process::id())
}

fn join(space: &str, seats: u16, role: Role) -> Opened {
	open_in(&Place::new(space, seats).unwrap(), &[], role, None).unwrap()
}

fn peers(session: &Session) -> usize {
	session.peers().len()
}

fn until(what: &str, mut done: impl FnMut() -> bool) -> Duration {
	let start = Instant::now();
	while !done() {
		assert!(start.elapsed() < Duration::from_secs(15), "timeout: {what}");
		std::thread::sleep(Duration::from_millis(5));
	}
	start.elapsed()
}

/// 自分の試験ファイルを別のプロセスで動かす。`hello/<名前>` を送り続ける送り手になる。
#[test]
#[ignore = "ほかの試験が別のプロセスとして使う"]
fn child_sender() {
	let Ok(space) = std::env::var("UN_LINK_TEST_SPACE") else { return };
	let session = join(&space, 16, Role::Sender).session;
	let key = format!("hello/{}", std::process::id());
	println!("READY");
	std::io::stdout().flush().unwrap();
	let start = Instant::now();
	while start.elapsed() < Duration::from_secs(40) {
		session.put(&key, "x").wait().unwrap();
		std::thread::sleep(Duration::from_millis(20));
	}
}

struct Sender(Child);
impl Drop for Sender {
	fn drop(&mut self) {
		let _ = self.0.kill();
		let _ = self.0.wait();
	}
}
fn start(space: &str) -> Sender {
	let mut command = Command::new(std::env::current_exe().unwrap());
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		command.creation_flags(CREATE_NO_WINDOW);
	}
	let mut child = command
		.args(["--ignored", "--exact", "child_sender", "--nocapture"])
		.env("UN_LINK_TEST_SPACE", space)
		.stdout(Stdio::piped())
		.stderr(Stdio::null())
		.spawn()
		.unwrap();
	let ready = BufReader::new(child.stdout.take().unwrap())
		.lines()
		.map_while(Result::ok)
		.any(|l| l.contains("READY"));
	assert!(ready);
	Sender(child)
}

#[test]
fn processes_meet_and_a_killed_one_frees_its_seat() {
	let space = space("kill");
	let receiver = join(&space, 16, Role::Receiver).session;
	let heard = receiver.declare_subscriber("hello/**").wait().unwrap();
	let from = |id: u32| {
		until("hello", || {
			heard
				.recv_timeout(Duration::from_millis(50))
				.ok()
				.flatten()
				.is_some_and(|s| s.key_expr().as_str() == format!("hello/{id}"))
		})
	};
	let a = start(&space);
	let b = start(&space);
	println!("first {:?} second {:?}", from(a.0.id()), from(b.0.id()));
	until("two", || peers(&receiver) == 2);
	drop(a);
	println!("noticed the kill after {:?}", until("one left", || peers(&receiver) == 1));
	let c = start(&space);
	println!("replacement heard after {:?}", from(c.0.id()));
	until("two again", || peers(&receiver) == 2);
}

#[test]
fn six_opening_at_once_all_meet_once() {
	let space = space("race");
	let sessions: Vec<Session> = std::thread::scope(|s| {
		let all: Vec<_> = (0..6).map(|_| s.spawn(|| join(&space, 16, Role::Sender).session)).collect();
		all.into_iter().map(|h| h.join().unwrap()).collect()
	});
	for session in &sessions {
		until("five peers", || peers(session) == 5);
	}
	let subs: Vec<_> = sessions.iter().map(|s| s.declare_subscriber("race").wait().unwrap()).collect();
	std::thread::sleep(Duration::from_millis(500));
	for i in 0..20u8 {
		sessions[3].put("race", vec![i]).wait().unwrap();
	}
	std::thread::sleep(Duration::from_millis(500));
	for sub in &subs {
		let got: Vec<u8> = std::iter::from_fn(|| sub.try_recv().ok().flatten())
			.map(|s| s.payload().to_bytes()[0])
			.collect();
		assert_eq!(got, (0..20).collect::<Vec<_>>());
	}
}

#[test]
fn a_full_house_still_reaches_those_who_have_a_seat() {
	let space = space("full");
	let open = || join(&space, 2, Role::Sender).session;
	let (_a, _b) = (open(), open());
	let late = join(&space, 2, Role::Sender);
	assert!(late.seat.is_none() && late.refused.is_none());
	let late = late.session;
	until("both", || peers(&late) == 2);
}

/// OS の一覧に、このプロセスの TCP も UDP も無い。
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn nothing_faces_the_network() {
	let space = space("net");
	let _a = join(&space, 16, Role::Sender).session;
	let b = join(&space, 16, Role::Sender).session;
	until("met", || peers(&b) == 1);
	// 一覧が本当にこのプロセスを写すことを、自分で開いた番号で確かめる。
	let known = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
	let known = known.local_addr().unwrap().to_string();
	let (tool, option) = if cfg!(windows) { ("netstat", "-ano") } else { ("ss", "-tuanp") };
	let list = Command::new(tool).arg(option).output().unwrap();
	let list = String::from_utf8_lossy(&list.stdout).into_owned();
	let mine = std::process::id().to_string();
	let ours: Vec<_> = list
		.lines()
		.filter(|l| l.split_whitespace().last() == Some(&mine) || l.contains(&format!("pid={mine},")))
		.collect();
	assert!(ours.len() == 1 && ours[0].contains(&known), "{ours:?}");
}

/// U.N. Avatar の描画の形。自分を起動した窓の場と共通の場へ、1つのセッションで入る。
#[test]
fn one_session_reaches_two_places() {
	let (window, shared) = (Place::new(space("window"), 1).unwrap(), Place::new(space("shared"), 16).unwrap());
	let renderer = open_in(&window, std::slice::from_ref(&shared), Role::Receiver, None)
		.unwrap()
		.session;
	let heard = renderer.declare_subscriber("two/**").wait().unwrap();
	let a = open_in(&window, &[], Role::Sender, None).unwrap();
	let b = open_in(&shared, &[], Role::Sender, None).unwrap();
	assert_eq!((a.seat, b.seat), (Some(0), Some(0)));
	until("both places", || peers(&renderer) == 2);
	for (from, key) in [(&a, "two/window"), (&b, "two/shared")] {
		until(key, || {
			from.session.put(key, "x").wait().unwrap();
			heard
				.recv_timeout(Duration::from_millis(50))
				.ok()
				.flatten()
				.is_some_and(|s| s.key_expr().as_str() == key)
		});
	}
	// 別の場の人どうしは会わない。
	assert_eq!((peers(&a.session), peers(&b.session)), (1, 1));
}

#[test]
fn a_bad_place_is_refused() {
	for name in ["", "a/b", r"a\b", "a#b"] {
		assert!(Place::new(name, 1).is_err(), "{name}");
	}
	assert!(Place::new("a", 0).is_err());
}
