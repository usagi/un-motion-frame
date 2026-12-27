//! 版1 (crates.io の 1.1.0 そのもの) と、まだ無い後の版との付き合い。

use std::time::{Duration, Instant};
use un_motion_frame::*;
use un_motion_frame_zenoh::*;

fn full() -> UNMotionFrame {
	let transform = TransformSample {
		translation: Some(Vec3f { x: 1., y: 2., z: 3. }),
		rotation: Some(Quatf {
			x: 0.,
			y: 0.,
			z: 0.,
			w: 1.,
		}),
		scale: None,
		linear_velocity: None,
		angular_velocity: None,
	};
	let mut frame = UNMotionFrame::new(7);
	frame.header.stream_id = Some("cam".into());
	frame.header.coordinate_space = CoordinateSpace::Vmc;
	frame.sources.push(MotionSourceInfo {
		source_id: "webcam".into(),
		source_kind: MotionSourceKind::WebcamPose,
		display_name: None,
		confidence: 1.,
		latency_ns: Some(5),
		state: TrackingState::Valid,
	});
	frame.body = Some(BodyMotion {
		tracking_state: TrackingState::Partial,
		confidence: 0.5,
		humanoid: Some(HumanoidPose {
			root: None,
			bones: vec![BoneSample {
				bone: HumanoidBone::LeftHand,
				transform: transform.clone(),
				confidence: 0.9,
				source_index: Some(0),
				state: SampleState::Held,
			}],
		}),
	});
	frame.face = Some(FaceMotion {
		tracking_state: TrackingState::Valid,
		confidence: 0.75,
		head: Some(transform.clone()),
		expressions: vec![expression("jawOpen", 0.25)],
	});
	frame.right_hand = Some(HandMotion {
		tracking_state: TrackingState::Valid,
		confidence: 1.,
		wrist: None,
		fingers: vec![FingerPose {
			finger: Finger::Ring,
			joints: vec![transform],
			confidence: 1.,
		}],
	});
	for value in [
		MotionSignalValue::Bool(true),
		MotionSignalValue::Scalar(0.5),
		MotionSignalValue::Vec2(Vec2f { x: 1., y: 2. }),
		MotionSignalValue::Vec3(Vec3f { x: 1., y: 2., z: 3. }),
		MotionSignalValue::Quat(Quatf {
			x: 0.,
			y: 0.,
			z: 0.,
			w: 1.,
		}),
	] {
		frame.signals.push(signal(value));
	}
	frame.sender_id = Some("sender".into());
	frame
}
fn signal(value: MotionSignalValue) -> MotionSignal {
	MotionSignal {
		name: "s".into(),
		value,
		confidence: 1.,
		source_index: None,
		state: SampleState::Valid,
	}
}
fn expression(name: &str, value: f32) -> ExpressionSample {
	ExpressionSample {
		name: name.into(),
		value,
		confidence: 1.,
		source_index: None,
		state: SampleState::Valid,
	}
}
fn voice() -> MouthMotion {
	MouthMotion {
		origin: MouthOrigin::Voice,
		state: MouthState::Active,
		vowels: [0.5, 0., 0.25, 0., 0.],
		closed: 0.125,
		age_ns: Some(3),
	}
}

#[test]
fn v2_keeps_everything() {
	let mut frame = full();
	frame.mouth = Some(voice());
	frame.subject = Subject {
		kind: SubjectKind::Other,
		id: Some("guest".into()),
	};
	frame.sent_age_ns = Some(9);
	frame.header.length_unit = LengthUnit::ShoulderWidth;
	frame.header.stream_id = Some(String::new());
	frame
		.face
		.as_mut()
		.unwrap()
		.expressions
		.extend(ARKIT_EXPRESSIONS.map(|n| expression(n, 0.5)));
	frame.eyes = Some(EyeMotion {
		tracking_state: TrackingState::Recovering,
		confidence: 0.5,
		left_gaze: None,
		right_gaze: Some(GazeSample {
			origin: None,
			direction: Vec3f { x: 0., y: 0., z: 1. },
			target: Some(Vec3f { x: 0., y: 0., z: 0. }),
			confidence: 0.25,
			source_index: Some(u16::MAX),
		}),
		combined_gaze: None,
		blink_left: Some(0.),
		blink_right: None,
	});
	frame.signals.push(signal(MotionSignalValue::Bool(false)));
	frame.metadata.schema_name = "other".into();
	frame.metadata.notes = vec![String::new(), "note".into()];
	frame.metadata.extensions.push(MotionExtension {
		namespace: "a".into(),
		name: "b".into(),
		value: "c".into(),
	});
	frame.parts.body.absence = Some(Absence::Unknown);
	frame.parts.left_hand = PartInfo {
		age_ns: Some(4),
		absence: Some(Absence::OutOfView),
		state: Some(SampleState::Inferred),
	};
	frame.body.as_mut().unwrap().humanoid.as_mut().unwrap().bones[0].state = SampleState::Fallback;
	assert_eq!(decode_frame(&encode_frame(&frame).unwrap()).unwrap(), frame);
}

#[test]
fn the_published_v1_reads_what_we_write_for_it() {
	let mut frame = full();
	frame.mouth = Some(voice());
	let old = v1_wire::decode_frame(&encode_frame_v1(&frame).unwrap().unwrap()).unwrap();
	assert_eq!((old.header.version_major, old.header.version_minor, old.header.sequence), (1, 1, 7));
	assert_eq!(old.metadata.schema_version, "1.1.0");
	assert_eq!(old.body.unwrap().humanoid.unwrap().bones[0].bone, v1_frame::HumanoidBone::LeftHand);
	assert_eq!(old.signals.len(), 5);
	let face = old.face.unwrap();
	assert!(face.head.is_some());
	let got: Vec<_> = face.expressions.iter().map(|e| (e.name.as_str(), e.value)).collect();
	assert_eq!(got[0], ("jawOpen", 0.25));
	assert_eq!(
		got[1..],
		[
			("UNMic_A", 0.5),
			("UNMic_I", 0.),
			("UNMic_U", 0.25),
			("UNMic_E", 0.),
			("UNMic_O", 0.),
			("UNMic_Close", 0.125)
		]
	);
}

#[test]
fn we_read_what_the_published_v1_writes() {
	let mut old = v1_frame::UNMotionFrame::new(3);
	old.header.stream_id = Some("cam".into());
	old.signals.push(v1_frame::MotionSignal {
		name: "s".into(),
		value: v1_frame::MotionSignalValue::Vec3(v1_frame::Vec3f { x: 1., y: 2., z: 3. }),
		confidence: 1.,
		source_index: None,
		state: v1_frame::SampleState::Valid,
	});
	let expression = |name: &str, value| v1_frame::ExpressionSample {
		name: name.into(),
		value,
		confidence: 1.,
		source_index: None,
		state: v1_frame::SampleState::Valid,
	};
	old.face = Some(v1_frame::FaceMotion {
		tracking_state: v1_frame::TrackingState::Valid,
		confidence: 1.,
		head: None,
		expressions: MIC_EXPRESSIONS.map(|n| expression(n, 0.)).to_vec(),
	});
	let read = |old: &v1_frame::UNMotionFrame| decode_frame_v1(&v1_wire::encode_frame(old).unwrap()).unwrap();
	let new = read(&old);
	assert_eq!((new.header.version_major, new.header.sequence), (2, 3));
	assert_eq!(new.signals, [signal(MotionSignalValue::Vec3(Vec3f { x: 1., y: 2., z: 3. }))]);
	assert_eq!(
		new.mouth.as_ref().map(|m| (m.origin, m.state)),
		Some((MouthOrigin::Voice, MouthState::Silent))
	);
	assert!(new.face.is_none() && !new.moves_body() && new.sender_id.is_none());
	// 6つそろわなければ口ではない。表情として残す。
	old.face.as_mut().unwrap().expressions.pop();
	let new = read(&old);
	assert!(new.mouth.is_none());
	assert_eq!(new.face.unwrap().expressions.len(), 5);
}

#[test]
fn v1_round_trip_changes_only_what_v1_cannot_say() {
	let mut frame = full();
	frame.mouth = Some(voice());
	let mut back = decode_frame_v1(&encode_frame_v1(&frame).unwrap().unwrap()).unwrap();
	assert_eq!(back.mouth.as_ref().unwrap().age_ns, None);
	back.mouth.as_mut().unwrap().age_ns = Some(3);
	assert_eq!(back, frame);
}

#[test]
fn a_lost_face_does_not_come_back_with_the_mouth() {
	let mut frame = full();
	frame.face.as_mut().unwrap().tracking_state = TrackingState::Lost;
	frame.mouth = Some(MouthMotion {
		origin: MouthOrigin::Speech,
		state: MouthState::Muted,
		..Default::default()
	});
	let face = v1_wire::decode_frame(&encode_frame_v1(&frame).unwrap().unwrap())
		.unwrap()
		.face
		.unwrap();
	assert!(face.head.is_none() && face.tracking_state == v1_frame::TrackingState::Valid);
	assert_eq!(
		face.expressions.iter().map(|e| (e.name.as_str(), e.value)).collect::<Vec<_>>(),
		SPEECH_EXPRESSIONS.map(|n| (n, 0.))
	);
	// 口が無ければ、見失った顔のまま。
	frame.mouth = None;
	let face = v1_wire::decode_frame(&encode_frame_v1(&frame).unwrap().unwrap())
		.unwrap()
		.face
		.unwrap();
	assert_eq!(face.tracking_state, v1_frame::TrackingState::Lost);
}

/// 版1 の知らない名前が1つでもあると、版1 はフレーム全体を読めない。
#[test]
fn v1_never_meets_a_name_it_does_not_know() {
	let mut frame = full();
	frame.header.length_unit = LengthUnit::ShoulderWidth;
	frame.parts.right_hand.absence = Some(Absence::Occluded);
	frame.face.as_mut().unwrap().expressions[0].state = SampleState::Fallback;
	frame.signals[0].state = SampleState::Fallback;
	frame.signals.push(signal(MotionSignalValue::Unknown));
	let bones = &mut frame.body.as_mut().unwrap().humanoid.as_mut().unwrap().bones;
	bones[0].state = SampleState::Fallback;
	let mut unknown = bones[0].clone();
	unknown.bone = HumanoidBone::Unknown;
	bones.push(unknown);
	let fingers = &mut frame.right_hand.as_mut().unwrap().fingers;
	fingers.push(FingerPose {
		finger: Finger::Unknown,
		..fingers[0].clone()
	});
	let old = v1_wire::decode_frame(&encode_frame_v1(&frame).unwrap().unwrap()).unwrap();
	assert_eq!(old.header.length_unit, v1_frame::LengthUnit::Normalized);
	let bones = old.body.unwrap().humanoid.unwrap().bones;
	assert_eq!((bones.len(), bones[0].state), (1, v1_frame::SampleState::Held));
	assert_eq!(old.face.unwrap().expressions[0].state, v1_frame::SampleState::Held);
	assert_eq!((old.signals.len(), old.signals[0].state), (5, v1_frame::SampleState::Held));
	assert_eq!(old.right_hand.unwrap().fingers.len(), 1);
}

#[test]
fn another_body_is_never_sent_as_v1() {
	for kind in [SubjectKind::Companion, SubjectKind::Other, SubjectKind::Unknown] {
		let mut frame = full();
		frame.subject.kind = kind;
		assert!(encode_frame_v1(&frame).unwrap().is_none());
	}
}

/// 後の版の送り手: 項目が増え、知らない番号を使う。
#[test]
fn a_later_version_is_still_readable() {
	use prost::Message;
	#[derive(Clone, PartialEq, Message)]
	struct Kind {
		#[prost(int32, tag = "1")]
		kind: i32,
		#[prost(string, tag = "90")]
		new: String,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Mouth {
		#[prost(int32, tag = "1")]
		origin: i32,
		#[prost(int32, tag = "2")]
		state: i32,
		#[prost(float, tag = "3")]
		a: f32,
		#[prost(message, repeated, tag = "90")]
		tongue: Vec<Kind>,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Bone {
		#[prost(int32, tag = "1")]
		bone: i32,
		#[prost(int32, tag = "5")]
		state: i32,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Pose {
		#[prost(message, repeated, tag = "2")]
		bones: Vec<Bone>,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Body {
		#[prost(int32, tag = "1")]
		tracking_state: i32,
		#[prost(message, optional, tag = "3")]
		humanoid: Option<Pose>,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Expression {
		#[prost(int32, tag = "1")]
		arkit: i32,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Face {
		#[prost(message, repeated, tag = "4")]
		expressions: Vec<Expression>,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Signal {
		#[prost(float, optional, tag = "3")]
		scalar: Option<f32>,
		#[prost(float, repeated, tag = "90")]
		matrix: Vec<f32>,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Part {
		#[prost(int32, optional, tag = "2")]
		absence: Option<i32>,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Parts {
		#[prost(message, optional, tag = "2")]
		face: Option<Part>,
	}
	#[derive(Clone, PartialEq, Message)]
	struct Later {
		#[prost(message, optional, tag = "3")]
		body: Option<Body>,
		#[prost(message, optional, tag = "4")]
		face: Option<Face>,
		#[prost(message, repeated, tag = "8")]
		signals: Vec<Signal>,
		#[prost(message, optional, tag = "10")]
		subject: Option<Kind>,
		#[prost(message, optional, tag = "11")]
		mouth: Option<Mouth>,
		#[prost(message, optional, tag = "13")]
		parts: Option<Parts>,
		#[prost(string, tag = "90")]
		tail: String,
	}
	let later = Later {
		body: Some(Body {
			tracking_state: 999,
			humanoid: Some(Pose {
				bones: vec![Bone { bone: 999, state: 1 }, Bone { bone: 1, state: 999 }],
			}),
		}),
		face: Some(Face {
			expressions: vec![Expression { arkit: 999 }, Expression { arkit: -1 }, Expression { arkit: 25 }],
		}),
		signals: vec![
			Signal {
				scalar: None,
				matrix: vec![1., 2.],
			},
			Signal {
				scalar: Some(0.5),
				matrix: vec![],
			},
		],
		subject: Some(Kind {
			kind: 999,
			new: "cat".into(),
		}),
		mouth: Some(Mouth {
			origin: 999,
			state: 999,
			a: 2.,
			tongue: vec![Kind::default()],
		}),
		parts: Some(Parts {
			face: Some(Part { absence: Some(999) }),
		}),
		tail: "new".into(),
	};
	// 項目の並びをつなぐと、2つのメッセージを合わせた物になる。
	let mut payload = encode_frame(&UNMotionFrame::new(5)).unwrap();
	payload.extend(later.encode_to_vec());
	let frame = decode_frame(&payload).unwrap();
	assert_eq!(
		frame.face.unwrap().expressions[..]
			.iter()
			.map(|e| e.name.as_str())
			.collect::<Vec<_>>(),
		["jawOpen"]
	);
	assert_eq!((frame.header.sequence, frame.subject.kind), (5, SubjectKind::Unknown));
	assert_eq!(frame.parts.face.absence, Some(Absence::Unknown));
	let mouth = frame.mouth.unwrap();
	assert_eq!(
		(mouth.origin, mouth.state, mouth.vowels[0]),
		(MouthOrigin::Unknown, MouthState::Unknown, 1.)
	);
	let body = frame.body.unwrap();
	assert_eq!(body.tracking_state, TrackingState::Unknown);
	let bones = body.humanoid.unwrap().bones;
	assert_eq!(
		(bones.len(), bones[0].bone, bones[0].state),
		(1, HumanoidBone::Hips, SampleState::Missing)
	);
	assert_eq!(frame.signals.len(), 1);
	assert_eq!(frame.signals[0].value, MotionSignalValue::Scalar(0.5));
}

#[test]
fn a_receiver_of_both_takes_each_frame_once_and_falls_back() {
	let mut backend = InMemoryBackend::new();
	let subscriber = Subscriber::declare_with_v1(&mut backend, ZenohTopicStrategy::default()).unwrap();
	let mut publisher = Publisher::new(backend.clone()).with_v1(true);
	let mut frame = full();
	frame.sender_id = None;
	for sequence in 0..3 {
		frame.header.sequence = sequence;
		publisher.send(&frame).unwrap();
	}
	let keys: Vec<_> = backend.published().iter().map(|p| p.key_expr.clone()).collect();
	assert_eq!(keys[..2], ["un-motion/frame/v2", "un-motion/frame/v1"]);
	let got: Vec<u64> = std::iter::from_fn(|| subscriber.try_recv_frame().unwrap())
		.map(|f| f.header.sequence)
		.collect();
	assert_eq!(got, [0, 1, 2]);

	let mut reader = FrameReader::new(ZenohTopicStrategy::default());
	let message = |key: &str, payload: Vec<u8>| ReceivedMessage {
		key_expr: key.into(),
		payload,
	};
	let mine = full();
	let mut other = full();
	other.sender_id = Some("another PC, same stream name".into());
	let mut anonymous = full();
	anonymous.sender_id = None;
	let v1 = |f: &UNMotionFrame| message("un-motion/frame/v1", encode_frame_v1(f).unwrap().unwrap());
	let start = Instant::now();
	let at = |ms| start + Duration::from_millis(ms);
	assert!(reader.read(&v1(&mine), at(0)).unwrap().is_some());
	assert!(
		reader
			.read(&message("un-motion/frame/v2", encode_frame(&mine).unwrap()), at(10))
			.unwrap()
			.is_some()
	);
	assert!(reader.read(&v1(&mine), at(500)).unwrap().is_none());
	assert!(reader.read(&v1(&other), at(500)).unwrap().is_some());
	assert!(reader.read(&v1(&anonymous), at(500)).unwrap().is_some());
	assert!(reader.read(&v1(&mine), at(1010)).unwrap().is_some());
	for key in ["un-motion/frame/v3", "un-motion/frame/other", "un-motion/framework/v2"] {
		assert!(reader.read(&message(key, vec![1]), at(0)).unwrap().is_none(), "{key}");
	}
}

#[test]
fn a_chosen_base_keeps_its_name() {
	let strategy = ZenohTopicStrategy::new("face/main", TopicMode::ByStreamId);
	assert_eq!(strategy.key_expr_for_frame(&full()), "face/main/v2/cam");
	assert_eq!(strategy.major_of("face/main/v1/cam"), Some(1));
}

#[test]
fn bytes_of_another_kind_are_refused() {
	for payload in [vec![], encode_frame_v1(&full()).unwrap().unwrap(), b"hello".to_vec()] {
		assert!(decode_frame(&payload).is_err(), "{payload:?}");
	}
	let whole = encode_frame(&full()).unwrap();
	assert!(decode_frame(&whole[..whole.len() - 1]).is_err());
}

/// 版1 の指だけは、体と違う軸で流れていた。
#[test]
fn v1_fingers_are_turned_to_the_axes_of_the_body() {
	let turned = |space, version2: [f32; 4]| {
		let mut frame = full();
		frame.header.coordinate_space = space;
		let [x, y, z, w] = version2;
		let rotation = Some(Quatf { x, y, z, w });
		frame.right_hand.as_mut().unwrap().fingers[0].joints[0].rotation = rotation;
		frame.right_hand.as_mut().unwrap().wrist = Some(TransformSample {
			translation: None,
			rotation,
			scale: None,
			linear_velocity: None,
			angular_velocity: None,
		});
		let payload = encode_frame_v1(&frame).unwrap().unwrap();
		assert_eq!(decode_frame_v1(&payload).unwrap(), frame);
		let hand = v1_wire::decode_frame(&payload).unwrap().right_hand.unwrap();
		let q = hand.fingers[0].joints[0].rotation.unwrap();
		assert_eq!(hand.wrist.unwrap().rotation.unwrap().x, x);
		[q.x, q.y, q.z, q.w]
	};
	let q = [0.5, -0.5, 0.5, 0.5];
	assert_eq!(turned(CoordinateSpace::UNMotion, q), [-0.5, 0.5, 0.5, 0.5]);
	assert_eq!(turned(CoordinateSpace::Vmc, q), q);
}

#[test]
fn v1_expression_names_become_official() {
	let mut old = v1_frame::UNMotionFrame::new(1);
	let names = ["JawOpen", "arkit:mouthClose", "eye_blink_left", "vmc:jawOpen", "Joy", "jawOpen"];
	old.face = Some(v1_frame::FaceMotion {
		tracking_state: v1_frame::TrackingState::Valid,
		confidence: 1.,
		head: None,
		expressions: (names.iter().zip(1u8..))
			.map(|(name, i)| v1_frame::ExpressionSample {
				name: name.to_string(),
				value: i.into(),
				confidence: 1.,
				source_index: None,
				state: v1_frame::SampleState::Valid,
			})
			.collect(),
	});
	let face = decode_frame_v1(&v1_wire::encode_frame(&old).unwrap()).unwrap().face.unwrap();
	assert_eq!(
		face.expressions.iter().map(|e| (e.name.as_str(), e.value)).collect::<Vec<_>>(),
		[
			("mouthClose", 2.),
			("eyeBlinkLeft", 3.),
			("vmc:jawOpen", 4.),
			("Joy", 5.),
			("jawOpen", 6.)
		]
	);
}

/// 版1 の視線は、正面が -Z の送り手があった。
#[test]
fn v1_gaze_always_looks_forward() {
	let read = |space, z| {
		let mut old = v1_frame::UNMotionFrame::new(1);
		old.header.coordinate_space = space;
		let gaze = v1_frame::GazeSample {
			origin: None,
			direction: v1_frame::Vec3f { x: 0.5, y: -0.25, z },
			target: None,
			confidence: 1.,
			source_index: None,
		};
		old.eyes = Some(v1_frame::EyeMotion {
			tracking_state: v1_frame::TrackingState::Valid,
			confidence: 1.,
			left_gaze: Some(gaze.clone()),
			right_gaze: Some(gaze.clone()),
			combined_gaze: Some(gaze),
			blink_left: None,
			blink_right: None,
		});
		let eyes = decode_frame_v1(&v1_wire::encode_frame(&old).unwrap()).unwrap().eyes.unwrap();
		[eyes.left_gaze, eyes.right_gaze, eyes.combined_gaze].map(|g| {
			let d = g.unwrap().direction;
			[d.x, d.y, d.z]
		})
	};
	use v1_frame::CoordinateSpace::{UNMotion, Vmc};
	assert_eq!(read(UNMotion, -0.75), [[0.5, -0.25, 0.75]; 3]);
	assert_eq!(read(UNMotion, 0.75), [[0.5, -0.25, 0.75]; 3]);
	assert_eq!(read(Vmc, -0.75), [[0.5, -0.25, -0.75]; 3]);
}
