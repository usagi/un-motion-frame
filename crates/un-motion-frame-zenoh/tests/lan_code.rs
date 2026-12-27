#![cfg(feature = "local-pipe")]
//! 合言葉でつなぐ道。試験は 127.0.0.1 だけで待ち、LAN へは何も出さない。

use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};
use un_link_session::{Session, Wait as _};
use un_motion_frame_zenoh::lan::{Code, Pass, Trouble, check, connect_to, listen_at};
use un_motion_frame_zenoh::local::{Lan, open_lan};

fn free() -> SocketAddr {
	UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap()
}

fn pass(code: &str) -> Pass {
	Pass::new(&Code::parse(code).unwrap()).unwrap()
}

fn join(pass: &Pass, listen: Option<SocketAddr>, connect: Option<SocketAddr>) -> Session {
	open_lan(&Lan {
		pass: Some(pass.clone()),
		listen: listen.map(|a| listen_at(a, "test")).into_iter().collect(),
		connect: connect.map(connect_to).into_iter().collect(),
		..Lan::default()
	})
	.unwrap()
}

fn peers(session: &Session) -> usize {
	session.peers().len()
}

fn until_met(session: &Session) {
	let start = Instant::now();
	while peers(session) == 0 {
		assert!(start.elapsed() < Duration::from_secs(10), "not met");
		std::thread::sleep(Duration::from_millis(5));
	}
}

#[test]
fn the_same_code_meets_and_both_kinds_of_message_arrive() {
	let address = free();
	// 別々の PC と同じに、証明書はそれぞれが作る。
	let sender = join(&pass("ABCD-EFGH-JKMN"), Some(address), None);
	let receiver = join(&pass("abcdefghjkmn"), None, Some(address));
	until_met(&receiver);
	let (tx, heard) = std::sync::mpsc::channel();
	let _motion = receiver
		.on_motion("t", move |sample| {
			tx.send(sample).unwrap();
		})
		.unwrap();
	let controls = un_link_session::Wait::wait(receiver.declare_subscriber("t")).unwrap();
	let arrive = |size: usize, wait: Duration| {
		sender.motion("t", &vec![7; size]).unwrap();
		let got = heard.recv_timeout(wait);
		assert!(controls.try_recv().unwrap().is_none());
		got.is_ok_and(|s| s.payload().to_bytes().as_ref() == vec![7; size])
	};
	// 動きは欠けてよい道なので、続けて送るうちに届けばよい。購読が伝わるのも、ここで待つ。
	for size in [2_800, 30_000] {
		assert!((0..50).any(|_| arrive(size, Duration::from_millis(200))), "{size}");
	}
	// 取りこぼせない便は、1度で必ず届く。
	for size in [2_800, 300_000].repeat(5) {
		assert!(arrive(size, Duration::from_secs(10)), "{size}");
	}
}

#[test]
fn another_code_never_meets() {
	let address = free();
	let sender = join(&pass("ABCD-EFGH-JKMN"), Some(address), None);
	let stranger = join(&pass("ABCD-EFGH-JKMP"), None, Some(address));
	std::thread::sleep(Duration::from_secs(3));
	assert_eq!((peers(&sender), peers(&stranger)), (0, 0));
}

#[test]
fn a_check_tells_a_wrong_code_from_an_absent_pc() {
	let address = free();
	let _sender = join(&pass("ABCD-EFGH-JKMN"), Some(address), None);
	let wait = Duration::from_secs(3);
	check(&pass("ABCD-EFGH-JKMN"), address, wait).unwrap();
	let wrong = check(&pass("ABCD-EFGH-JKMP"), address, wait);
	assert!(matches!(wrong, Err(Trouble::Refused)), "{wrong:?}");
	let absent = check(&pass("ABCD-EFGH-JKMN"), free(), wait);
	assert!(matches!(absent, Err(Trouble::NoAnswer)), "{absent:?}");
}

/// A legacy address must not silently open an unauthenticated listener.
#[test]
fn plaintext_endpoints_are_refused_even_with_a_paired_listener() {
	let (new, old) = (free(), free());
	assert!(
		open_lan(&Lan {
			pass: Some(pass("ABCD-EFGH-JKMN")),
			listen: vec![listen_at(new, "test"), format!("tcp/{old}")],
			..Default::default()
		})
		.is_err()
	);
	assert!(
		open_lan(&Lan {
			connect: vec![format!("tcp/{old}")],
			..Default::default()
		})
		.is_err()
	);
}

/// A saved address and code must work regardless of startup order, including
/// a replacement sender with a new session and certificate at that address.
#[test]
fn saved_peer_rejoins_without_rescanning() {
	let address = free();
	let receiver = join(&pass("ABCD-EFGH-JKMN"), None, Some(address));
	let (tx, heard) = std::sync::mpsc::channel();
	let _motion = receiver
		.on_motion("restart", move |sample| {
			tx.send(sample).unwrap();
		})
		.unwrap();
	for generation in [1u8, 2] {
		let sender = join(&pass("ABCD-EFGH-JKMN"), Some(address), None);
		until_met(&receiver);
		let start = Instant::now();
		loop {
			assert!(start.elapsed() < Duration::from_secs(10), "no frame from generation {generation}");
			sender.motion("restart", &[generation]).unwrap();
			if let Ok(sample) = heard.recv_timeout(Duration::from_millis(100))
				&& sample.payload().to_bytes().as_ref() == [generation]
			{
				break;
			}
		}
		sender.close().wait().unwrap();
	}
}
