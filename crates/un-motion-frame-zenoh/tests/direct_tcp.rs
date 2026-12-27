#![cfg(feature = "zenoh-transport")]

use std::time::Duration;
use un_motion_frame::UNMotionFrame;
use un_motion_frame_zenoh::{
	Publisher, Subscriber, ZenohSessionBackend, ZenohSessionConfig, ZenohSubscriberBackend, ZenohTopicStrategy,
	lan::{Code, Pass, connect_to, listen_at},
	local::{Lan, open_lan},
};

#[test]
fn legacy_tcp_never_joins_the_shared_bus() {
	let config = ZenohSessionConfig::default().with_connect_endpoint("tcp/127.0.0.1:47447");
	assert!(ZenohSubscriberBackend::open(&config).is_err());
}

#[test]
fn subscriber_connects_to_explicit_publisher_endpoint() {
	let address = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
	let pass = Pass::new(&Code::generate().unwrap()).unwrap();
	let source = open_lan(&Lan {
		listen: vec![listen_at(address, "test")],
		pass: Some(pass.clone()),
		..Default::default()
	})
	.unwrap();
	let mut publisher = Publisher::new(ZenohSessionBackend::from_session(source));
	let receiver = open_lan(&Lan {
		connect: vec![connect_to(address)],
		pass: Some(pass),
		..Default::default()
	})
	.unwrap();
	let mut subscriber_backend = ZenohSubscriberBackend::from_session(receiver);
	let subscriber = Subscriber::declare(&mut subscriber_backend, ZenohTopicStrategy::default()).expect("declare subscriber");

	let mut received = None;
	for sequence in 1..=20 {
		publisher.send(&UNMotionFrame::new(sequence)).expect("publish frame");
		if let Some(frame) = subscriber.recv_frame_timeout(Duration::from_millis(100)).expect("receive frame") {
			received = Some(frame);
			break;
		}
	}
	let frame = received.expect("frame before retry budget expires");
	assert!((1..=20).contains(&frame.header.sequence));
}
