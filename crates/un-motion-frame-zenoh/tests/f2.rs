use un_motion_frame::{
	live::{Channel::*, *},
	*,
};
use un_motion_frame_zenoh::*;

fn packet(n: u64) -> UNMotionFrame {
	let mut f = UNMotionFrame::new(n);
	f.sender_id = Some("host".into());
	f.header.coordinate_space = CoordinateSpace::UNMotion;
	f
}
fn mic(n: u64) -> UNMotionFrame {
	let mut f = packet(n);
	f.mouth = Some(MouthMotion {
		origin: MouthOrigin::Voice,
		state: MouthState::Active,
		vowels: [0.; 5],
		closed: 1.,
		age_ns: None,
	});
	f
}
fn expr(name: &str, value: f32) -> ExpressionSample {
	ExpressionSample {
		name: name.into(),
		value,
		state: SampleState::Valid,
		confidence: 1.,
		source_index: None,
	}
}
fn face(n: u64) -> UNMotionFrame {
	let mut f = packet(n);
	f.face = Some(FaceMotion {
		tracking_state: TrackingState::Valid,
		confidence: 1.,
		head: None,
		expressions: vec![expr("blink", 0.), expr("joy", 0.3)],
	});
	f
}
fn live(f: UNMotionFrame) -> LiveFrame {
	LiveFrame::new(f, Controls::default()).unwrap()
}
fn receiver() -> Receiver {
	let mut r = Receiver::new(3);
	r.allow("trusted", Subject::default(), &CHANNELS).unwrap();
	r
}
#[test]
fn live_boundary() {
	let f = mic(1);
	let old = encode_frame(&f).unwrap();
	assert!(decode_live(&old).is_err());
	let mut absent = old;
	absent.extend([0x7a, 0]);
	assert!(decode_live(&absent).is_err());
	let mut bytes = encode_live(&live(f.clone()));
	assert!(decode_frame(&bytes).is_err());
	bytes.extend([0x7a, 3, 0x0a, 1, 99]);
	assert_eq!(decode_live(&bytes).unwrap(), live(f));
	let mut missing = packet(0);
	missing.sender_id = None;
	assert!(LiveFrame::new(missing, Controls::default()).is_err());
	let mut old = packet(0);
	old.header.version_major = 1;
	assert!(encode_frame(&old).is_err());
	let mut muted = mic(2);
	muted.mouth.as_mut().unwrap().state = MouthState::Muted;
	let muted = live(muted);
	assert!(muted.corrected_silence());
	assert_eq!(muted.frame().mouth.as_ref().unwrap().closed, 0.);
}
#[test]
fn independent_state_and_loss() {
	let mut r = receiver();
	let blink = Item::Expression("blink".into());
	let joy = Item::Expression("joy".into());
	r.receive(0, "trusted", &live(face(0))).unwrap();
	assert!(r.get(Expressions, &blink).is_some());
	for (n, state) in [SampleState::Held, SampleState::Fallback, SampleState::Decayed]
		.into_iter()
		.enumerate()
	{
		let mut f = face(n as u64 + 1);
		f.parts.face.state = Some(state);
		assert!(r.receive(99_999_999, "trusted", &live(f)).unwrap().accepted.is_empty());
	}
	r.advance(100_000_000).unwrap();
	assert!(r.get(Expressions, &blink).is_none());
	assert!(r.selected(Expressions).is_some());
	let mut f = face(4);
	f.face.as_mut().unwrap().expressions.pop();
	f.parts.face.state = Some(SampleState::Inferred);
	r.receive(110_000_000, "trusted", &live(f)).unwrap();
	assert!(r.get(Expressions, &blink).unwrap().1.inferred);
	assert!(r.get(Expressions, &joy).is_none());
	let mut f = face(5);
	f.parts.face.absence = Some(Absence::Occluded);
	r.receive(120_000_000, "trusted", &live(f)).unwrap();
	assert!(r.get(Expressions, &blink).is_none());
	let mut f = face(6);
	f.face.as_mut().unwrap().tracking_state = TrackingState::Lost;
	r.receive(130_000_000, "trusted", &live(f)).unwrap();
	assert!(r.get(Expressions, &joy).is_none());
	r.receive(140_000_000, "trusted", &live(face(7))).unwrap();
	let mut f = face(8);
	f.face.as_mut().unwrap().expressions[0].state = SampleState::Missing;
	r.receive(150_000_000, "trusted", &live(f)).unwrap();
	assert!(r.get(Expressions, &blink).is_none() && r.get(Expressions, &joy).is_some());
}
#[test]
fn conflict_retire_and_boundaries() {
	let mut r = receiver();
	let mixed = LiveFrame::new(
		mic(0),
		Controls {
			release: vec![Voice, Voice],
			lost: vec![],
		},
	)
	.unwrap();
	assert_eq!(r.receive(0, "trusted", &mixed).unwrap().conflict, [Voice]);
	let v = live(mic(1));
	r.receive(1, "trusted", &v).unwrap();
	assert_eq!(r.receive(2, "trusted", &v).unwrap_err(), Reject::Duplicate);
	let o = r.selected(Voice).unwrap().clone();
	r.retire(&o);
	assert!(r.selected(Voice).is_none());
	assert_eq!(r.receive(3, "trusted", &live(mic(2))).unwrap_err(), Reject::Retired);
	assert_eq!(r.advance(2), Err(Reject::Clock));
	assert_eq!(r.limit_ns(Voice, Some(u64::MAX)), 250_000_000);
}
#[test]
fn old_wire_named_json_and_reimport() {
	let mut f = face(1);
	f.mouth = mic(1).mouth;
	let t = TransformSample {
		rotation: Some(Quatf {
			x: 0.1,
			y: 0.2,
			z: 0.,
			w: 0.95f32.sqrt(),
		}),
		translation: None,
		scale: None,
		linear_velocity: None,
		angular_velocity: None,
	};
	f.left_hand = Some(HandMotion {
		tracking_state: TrackingState::Valid,
		confidence: 1.,
		wrist: Some(t.clone()),
		fingers: vec![FingerPose {
			finger: Finger::Index,
			joints: vec![t],
			confidence: 1.,
		}],
	});
	f.eyes = Some(EyeMotion {
		tracking_state: TrackingState::Valid,
		confidence: 1.,
		left_gaze: None,
		right_gaze: None,
		combined_gaze: Some(GazeSample {
			direction: Vec3f { x: 0., y: 0., z: -1. },
			origin: None,
			target: None,
			confidence: 1.,
			source_index: None,
		}),
		blink_left: None,
		blink_right: None,
	});
	let bytes = encode_frame_v1(&f).unwrap().unwrap();
	let old = v1_wire::decode_frame(&bytes).unwrap();
	assert_eq!(old.left_hand.as_ref().unwrap().fingers[0].joints[0].rotation.unwrap().x, -0.1);
	let named = rmp_serde::to_vec_named(&old).unwrap();
	let json = serde_json::to_vec(&old).unwrap();
	let mut recording = (named.len() as u32).to_le_bytes().to_vec();
	recording.extend(named);
	let a = asset::message_pack(&bytes).unwrap();
	let b = asset::json(&json).unwrap();
	let c = asset::recording(&recording).unwrap().remove(0);
	assert_eq!(a.frame, b.frame);
	assert_eq!(a.frame, c.frame);
	assert_eq!(a.frame.left_hand, f.left_hand);
	assert!(a.corrected_gaze);
	assert_eq!(a.frame.eyes.as_ref().unwrap().combined_gaze.as_ref().unwrap().direction.z, 1.);
	assert_eq!(a.original_sender.as_deref(), Some("host"));
	assert_eq!(a.frame.mouth.as_ref().unwrap().closed, 1.);
	assert_eq!(a.frame.face.as_ref().unwrap().expressions.len(), 2);
	assert_eq!(a.frame, asset::normalize(a.frame.clone()).unwrap().frame);
	assert_eq!(
		a.replay(Subject::default(), "player", "take", 5)
			.unwrap()
			.frame()
			.sender_id
			.as_deref(),
		Some("player")
	);
	recording.pop();
	assert!(asset::recording(&recording).is_err());
	let mut bad = b.frame;
	bad.metadata.schema_version = "1.1.0".into();
	assert!(asset::normalize(bad).is_err());
}
#[test]
fn two_mouths_and_orphans() {
	let mut f = face(0);
	f.header.version_major = 1;
	f.header.version_minor = 1;
	f.metadata.schema_version = "1.1.0".into();
	let es = &mut f.face.as_mut().unwrap().expressions;
	es[0].source_index = Some(0);
	for prefix in ["UNMic", "UNSpeech"] {
		for suffix in ["A", "I", "U", "E", "O", "Close"] {
			es.push(expr(&format!("{prefix}_{suffix}"), if suffix == "A" { 1. } else { 0. }));
		}
	}
	assert!(asset::normalize(f.clone()).is_err()); // sender_id on a v1 frame
	f.sender_id = None;
	let a = asset::normalize(f.clone()).unwrap();
	assert_eq!(a.cleared_indices, 1);
	let streams = a.replay_all(Subject::default(), "replay", "mic", "tts", 0).unwrap();
	assert_eq!(streams.len(), 2);
	assert!(streams[1].frame().face.is_none());
	assert_eq!(streams[1].frame().header.stream_id.as_deref(), Some("tts"));
	assert_eq!(a.frame.mouth.unwrap().origin, MouthOrigin::Voice);
	assert_eq!(a.separate_speech.unwrap().origin, MouthOrigin::Speech);
	f.face.as_mut().unwrap().expressions.pop();
	assert!(asset::normalize(f).is_err());
}

#[test]
fn strict_topic_and_version() {
	let mut bus = InMemoryBackend::new();
	let strategy = ZenohTopicStrategy::new("test", TopicMode::ByStreamId);
	let sub = Subscriber::declare_live(&mut bus, strategy.clone()).unwrap();
	let mut p = Publisher::new(bus).with_strategy(strategy);
	let mut f = mic(2);
	f.header.stream_id = Some("mic/1".into());
	f.header.version_minor = 9;
	let input = live(f);
	p.send_live(&input).unwrap();
	let mut msg = sub.try_recv_message().unwrap();
	assert_eq!(sub.decode_live(&msg).unwrap(), input);
	msg.key_expr.push_str("/extra");
	assert!(sub.decode_live(&msg).is_err());
	assert!(p.with_v1(true).send_live(&input).is_err());
}
#[test]
fn ordered_series_and_independent_channels() {
	let mut rx = receiver();
	for (stream, n) in [("a", 1), ("b", 1)] {
		let mut f = face(n);
		f.header.stream_id = Some(stream.into());
		rx.receive(0, "trusted", &live(f)).unwrap();
	}
	assert_eq!(rx.items(Expressions).count(), 2);
	assert!(rx.items(Expressions).all(|(_, s, _)| s.stream.as_deref() == Some("b")));
	let mut f = mic(2);
	f.header.stream_id = Some("b".into());
	let ctrl = Controls {
		release: vec![Expressions],
		lost: vec![],
	};
	let next = decode_live(&encode_live(&LiveFrame::new(f, ctrl).unwrap())).unwrap();
	let report = rx.receive(1, "trusted", &next).unwrap();
	assert_eq!(report.accepted, [Voice]);
	assert_eq!(report.released, [Expressions]);
	assert_eq!(rx.items(Expressions).count(), 2);
	assert!(rx.items(Expressions).all(|(_, s, _)| s.stream.as_deref() == Some("a")));
	let mut invalid = face(3);
	invalid.face.as_mut().unwrap().expressions[0].source_index = Some(0);
	assert!(LiveFrame::new(invalid, Controls::default()).is_err());
}
#[test]
fn malformed_assets_and_state_defaults() {
	let mut f = face(0);
	f.header.version_major = 1;
	f.header.version_minor = 0;
	f.metadata.schema_version = "1.0.0".into();
	f.sender_id = None;
	let mut json = serde_json::to_value(&f).unwrap();
	json["face"]["expressions"][0].as_object_mut().unwrap().remove("state");
	let row = json.to_string();
	let records = asset::json_lines(&format!("{row}\n{row}")).unwrap();
	assert_eq!(records.len(), 2);
	assert_eq!(records[0].frame.face.as_ref().unwrap().expressions[0].state, SampleState::Valid);
	json["header"]["version_minor"] = 1.into();
	json["metadata"]["schema_version"] = "1.1.0".into();
	assert!(asset::json(json.to_string().as_bytes()).is_err());
	assert!(asset::recording(&u32::MAX.to_le_bytes()).is_err());
	assert!(asset::json_lines(&format!("{row}\n{{")).unwrap_err().to_string().contains("line 2"));
}

#[test]
fn draft_and_live_are_disjoint_even_with_a_shared_base() {
	for mode in [TopicMode::Frame, TopicMode::ByStreamId, TopicMode::ByPrimarySource] {
		let mut bus = InMemoryBackend::new();
		let s = ZenohTopicStrategy::new("un-motion/frame", mode);
		let previous = Subscriber::declare_with_v1(&mut bus, s.clone()).unwrap();
		let current = Subscriber::declare_live(&mut bus, s.clone()).unwrap();
		let mut publisher = Publisher::new(bus.clone()).with_strategy(s.clone());
		let f = mic(1);
		publisher.send(&f).unwrap();
		assert!(current.try_recv_message().is_none());
		assert!(previous.try_recv_frame().unwrap().is_some());
		publisher.send_live(&live(f)).unwrap();
		assert!(previous.try_recv_message().is_none());
		let msg = current.try_recv_message().unwrap();
		assert!(current.decode_live(&msg).is_ok());
		let nested = ZenohTopicStrategy::new("un-motion/frame/default", TopicMode::Frame);
		assert_ne!(msg.key_expr, nested.live_prefix().unwrap());
	}
	assert!(ZenohTopicStrategy::new("shared/**", TopicMode::Frame).live_subscription().is_err());
}
