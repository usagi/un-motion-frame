#![cfg(feature = "local-pipe")]
//! パイプと QUIC の両方を使う時。`local_pipe` は QUIC が1つも無い事を見るので、別のプロセスに分けてある。

use std::time::{Duration, Instant};
use un_link_session::{Session, Wait as _};
use un_motion_frame_zenoh::local::{Lan, Place, Role, open_in, open_lan};

fn space(name: &str) -> String {
	format!("un-link-test-{}-{name}", std::process::id())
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

fn lan(listen: &[&str], connect: &[&str]) -> Lan {
	let own = |all: &[&str]| all.iter().map(|s| s.to_string()).collect();
	Lan {
		pass: Some(un_link_session::lan::Pass::new(&un_link_session::lan::Code::parse("ABCD-EFGH-JKMN").unwrap()).unwrap()),
		listen: own(listen),
		connect: own(connect),
		..Lan::default()
	}
}

#[test]
fn a_lan_address_that_cannot_open_fails_at_once() {
	// 192.0.2.0/24 は説明用の番地で、この PC の物ではない。
	let start = Instant::now();
	let result = open_in(
		&Place::new(space("lan"), 16).unwrap(),
		&[],
		Role::Sender,
		Some(&lan(&["quic/192.0.2.1:47447"], &[])),
	);
	assert!(result.is_err());
	assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());
}

#[test]
fn meeting_by_pipe_and_by_quic_delivers_once() {
	let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
	let address = format!("quic/127.0.0.1:{port}");
	let place = Place::new(space("both"), 16).unwrap();
	let receiver = open_in(&place, &[], Role::Receiver, Some(&lan(&["quic/127.0.0.1:0"], &[&address])))
		.unwrap()
		.session;
	let (tx, heard) = std::sync::mpsc::channel();
	let _motion = receiver
		.on_motion("both", move |s| {
			let _ = tx.send(s);
		})
		.unwrap();
	// 送り手が開き直しても、同じように1度ずつ届く。
	for _ in 0..2 {
		let sender = open_in(&place, &[], Role::Sender, Some(&lan(&[&address], &[]))).unwrap().session;
		until("met", || peers(&receiver) == 1);
		std::thread::sleep(Duration::from_millis(1200));
		assert_eq!(peers(&receiver), 1);
		for i in 0..20u8 {
			sender.motion("both", &[i]).unwrap();
		}
		std::thread::sleep(Duration::from_millis(300));
		let got: Vec<u8> = std::iter::from_fn(|| heard.try_recv().ok())
			.map(|s| s.payload().to_bytes()[0])
			.collect();
		assert_eq!(got, (0..20).collect::<Vec<_>>());
		sender.close().wait().unwrap();
		until("gone", || peers(&receiver) == 0);
	}
}

/// 別の PC を選んだ受け手には、同じ PC の人の動きが混ざらない。
#[test]
fn lan_only_does_not_meet_this_pc() {
	let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
	let address = format!("quic/127.0.0.1:{port}");
	let far = open_lan(&lan(&[&address], &[])).unwrap();
	let receiver = open_lan(&lan(&[], &[&address])).unwrap();
	until("far", || peers(&receiver) == 1);
	std::thread::sleep(Duration::from_millis(1200));
	assert_eq!(receiver.peers().into_iter().collect::<Vec<_>>(), [far.id()]);
}
