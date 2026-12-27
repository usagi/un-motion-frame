//! 版2 の運ぶ形。正は `proto/un_motion_frame_v2.proto` で、この型と番号はそれに合わせる。
//!
//! `protoc` をビルドに要らなくするため、生成せずに書いてある。ずれは下の試験が見つける。

use prost::Message;
use un_motion_frame::live::{Channel, Controls, LiveFrame};
use un_motion_frame::*;

use crate::Error;

mod pb {
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Vec2 {
		#[prost(float, tag = "1")]
		pub x: f32,
		#[prost(float, tag = "2")]
		pub y: f32,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Vec3 {
		#[prost(float, tag = "1")]
		pub x: f32,
		#[prost(float, tag = "2")]
		pub y: f32,
		#[prost(float, tag = "3")]
		pub z: f32,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Quat {
		#[prost(float, tag = "1")]
		pub x: f32,
		#[prost(float, tag = "2")]
		pub y: f32,
		#[prost(float, tag = "3")]
		pub z: f32,
		#[prost(float, tag = "4")]
		pub w: f32,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Transform {
		#[prost(message, optional, tag = "1")]
		pub translation: Option<Vec3>,
		#[prost(message, optional, tag = "2")]
		pub rotation: Option<Quat>,
		#[prost(message, optional, tag = "3")]
		pub scale: Option<Vec3>,
		#[prost(message, optional, tag = "4")]
		pub linear_velocity: Option<Vec3>,
		#[prost(message, optional, tag = "5")]
		pub angular_velocity: Option<Vec3>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Header {
		#[prost(fixed32, tag = "1")]
		pub magic: u32,
		#[prost(uint32, tag = "2")]
		pub version_major: u32,
		#[prost(uint32, tag = "3")]
		pub version_minor: u32,
		#[prost(uint64, tag = "4")]
		pub sequence: u64,
		#[prost(int32, tag = "5")]
		pub timestamp_basis: i32,
		#[prost(fixed64, tag = "6")]
		pub capture_timestamp_ns: u64,
		#[prost(fixed64, tag = "7")]
		pub frame_timestamp_ns: u64,
		#[prost(fixed64, tag = "8")]
		pub processed_timestamp_ns: u64,
		#[prost(int32, tag = "9")]
		pub coordinate_space: i32,
		#[prost(int32, tag = "10")]
		pub handedness: i32,
		#[prost(int32, tag = "11")]
		pub length_unit: i32,
		#[prost(string, optional, tag = "12")]
		pub stream_id: Option<String>,
		#[prost(uint64, optional, tag = "13")]
		pub expected_dt_ns: Option<u64>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Source {
		#[prost(string, tag = "1")]
		pub source_id: String,
		#[prost(int32, tag = "2")]
		pub source_kind: i32,
		#[prost(string, optional, tag = "3")]
		pub display_name: Option<String>,
		#[prost(float, tag = "4")]
		pub confidence: f32,
		#[prost(uint64, optional, tag = "5")]
		pub latency_ns: Option<u64>,
		#[prost(int32, tag = "6")]
		pub state: i32,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Bone {
		#[prost(int32, tag = "1")]
		pub bone: i32,
		#[prost(message, optional, tag = "2")]
		pub transform: Option<Transform>,
		#[prost(float, tag = "3")]
		pub confidence: f32,
		#[prost(uint32, optional, tag = "4")]
		pub source_index: Option<u32>,
		#[prost(int32, tag = "5")]
		pub state: i32,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Pose {
		#[prost(message, optional, tag = "1")]
		pub root: Option<Transform>,
		#[prost(message, repeated, tag = "2")]
		pub bones: Vec<Bone>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Body {
		#[prost(int32, tag = "1")]
		pub tracking_state: i32,
		#[prost(float, tag = "2")]
		pub confidence: f32,
		#[prost(message, optional, tag = "3")]
		pub humanoid: Option<Pose>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Expression {
		#[prost(int32, tag = "1")]
		pub arkit: i32,
		#[prost(string, tag = "2")]
		pub name: String,
		#[prost(float, tag = "3")]
		pub value: f32,
		#[prost(float, tag = "4")]
		pub confidence: f32,
		#[prost(uint32, optional, tag = "5")]
		pub source_index: Option<u32>,
		#[prost(int32, tag = "6")]
		pub state: i32,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Face {
		#[prost(int32, tag = "1")]
		pub tracking_state: i32,
		#[prost(float, tag = "2")]
		pub confidence: f32,
		#[prost(message, optional, tag = "3")]
		pub head: Option<Transform>,
		#[prost(message, repeated, tag = "4")]
		pub expressions: Vec<Expression>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Gaze {
		#[prost(message, optional, tag = "1")]
		pub origin: Option<Vec3>,
		#[prost(message, optional, tag = "2")]
		pub direction: Option<Vec3>,
		#[prost(message, optional, tag = "3")]
		pub target: Option<Vec3>,
		#[prost(float, tag = "4")]
		pub confidence: f32,
		#[prost(uint32, optional, tag = "5")]
		pub source_index: Option<u32>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Eyes {
		#[prost(int32, tag = "1")]
		pub tracking_state: i32,
		#[prost(float, tag = "2")]
		pub confidence: f32,
		#[prost(message, optional, tag = "3")]
		pub left_gaze: Option<Gaze>,
		#[prost(message, optional, tag = "4")]
		pub right_gaze: Option<Gaze>,
		#[prost(message, optional, tag = "5")]
		pub combined_gaze: Option<Gaze>,
		#[prost(float, optional, tag = "6")]
		pub blink_left: Option<f32>,
		#[prost(float, optional, tag = "7")]
		pub blink_right: Option<f32>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct FingerPose {
		#[prost(int32, tag = "1")]
		pub finger: i32,
		#[prost(message, repeated, tag = "2")]
		pub joints: Vec<Transform>,
		#[prost(float, tag = "3")]
		pub confidence: f32,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Hand {
		#[prost(int32, tag = "1")]
		pub tracking_state: i32,
		#[prost(float, tag = "2")]
		pub confidence: f32,
		#[prost(message, optional, tag = "3")]
		pub wrist: Option<Transform>,
		#[prost(message, repeated, tag = "4")]
		pub fingers: Vec<FingerPose>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Signal {
		#[prost(string, tag = "1")]
		pub name: String,
		#[prost(bool, optional, tag = "2")]
		pub flag: Option<bool>,
		#[prost(float, optional, tag = "3")]
		pub scalar: Option<f32>,
		#[prost(message, optional, tag = "4")]
		pub vec2: Option<Vec2>,
		#[prost(message, optional, tag = "5")]
		pub vec3: Option<Vec3>,
		#[prost(message, optional, tag = "6")]
		pub quat: Option<Quat>,
		#[prost(float, tag = "7")]
		pub confidence: f32,
		#[prost(uint32, optional, tag = "8")]
		pub source_index: Option<u32>,
		#[prost(int32, tag = "9")]
		pub state: i32,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Extension {
		#[prost(string, tag = "1")]
		pub namespace: String,
		#[prost(string, tag = "2")]
		pub name: String,
		#[prost(string, tag = "3")]
		pub value: String,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Metadata {
		#[prost(string, tag = "1")]
		pub schema_name: String,
		#[prost(string, tag = "2")]
		pub schema_version: String,
		#[prost(string, optional, tag = "3")]
		pub producer: Option<String>,
		#[prost(string, repeated, tag = "4")]
		pub notes: Vec<String>,
		#[prost(message, repeated, tag = "5")]
		pub extensions: Vec<Extension>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Subject {
		#[prost(int32, tag = "1")]
		pub kind: i32,
		#[prost(string, optional, tag = "2")]
		pub id: Option<String>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Mouth {
		#[prost(int32, tag = "1")]
		pub origin: i32,
		#[prost(int32, tag = "2")]
		pub state: i32,
		#[prost(float, tag = "3")]
		pub a: f32,
		#[prost(float, tag = "4")]
		pub i: f32,
		#[prost(float, tag = "5")]
		pub u: f32,
		#[prost(float, tag = "6")]
		pub e: f32,
		#[prost(float, tag = "7")]
		pub o: f32,
		#[prost(float, tag = "8")]
		pub closed: f32,
		#[prost(uint64, optional, tag = "9")]
		pub age_ns: Option<u64>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct PartInfo {
		#[prost(uint64, optional, tag = "1")]
		pub age_ns: Option<u64>,
		#[prost(int32, optional, tag = "2")]
		pub absence: Option<i32>,
		#[prost(int32, optional, tag = "3")]
		pub state: Option<i32>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Parts {
		#[prost(message, optional, tag = "1")]
		pub body: Option<PartInfo>,
		#[prost(message, optional, tag = "2")]
		pub face: Option<PartInfo>,
		#[prost(message, optional, tag = "3")]
		pub eyes: Option<PartInfo>,
		#[prost(message, optional, tag = "4")]
		pub left_hand: Option<PartInfo>,
		#[prost(message, optional, tag = "5")]
		pub right_hand: Option<PartInfo>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Live {
		#[prost(int32, repeated, tag = "1")]
		pub release: Vec<i32>,
		#[prost(int32, repeated, tag = "2")]
		pub lost: Vec<i32>,
	}
	#[derive(Clone, PartialEq, prost::Message)]
	pub struct Frame {
		#[prost(message, optional, tag = "1")]
		pub header: Option<Header>,
		#[prost(message, repeated, tag = "2")]
		pub sources: Vec<Source>,
		#[prost(message, optional, tag = "3")]
		pub body: Option<Body>,
		#[prost(message, optional, tag = "4")]
		pub face: Option<Face>,
		#[prost(message, optional, tag = "5")]
		pub eyes: Option<Eyes>,
		#[prost(message, optional, tag = "6")]
		pub left_hand: Option<Hand>,
		#[prost(message, optional, tag = "7")]
		pub right_hand: Option<Hand>,
		#[prost(message, repeated, tag = "8")]
		pub signals: Vec<Signal>,
		#[prost(message, optional, tag = "9")]
		pub metadata: Option<Metadata>,
		#[prost(message, optional, tag = "10")]
		pub subject: Option<Subject>,
		#[prost(message, optional, tag = "11")]
		pub mouth: Option<Mouth>,
		#[prost(uint64, optional, tag = "12")]
		pub sent_age_ns: Option<u64>,
		#[prost(message, optional, tag = "13")]
		pub parts: Option<Parts>,
		#[prost(string, optional, tag = "14")]
		pub sender_id: Option<String>,
		#[prost(message, optional, tag = "15")]
		pub live: Option<Live>,
	}
}

/// 種類の名前と番号。0 と知らない番号は、`:` の右の名前として読む。
macro_rules! numbers {
	($($kind:ident: $other:ident => $to:ident, $from:ident { $($name:ident = $n:literal,)* })*) => {
		$(
			fn $to(kind: &$kind) -> i32 {
				match kind {
					$($kind::$name => $n,)*
					$kind::$other => 0,
				}
			}
			fn $from(n: i32) -> $kind {
				match n {
					$($n => $kind::$name,)*
					_ => $kind::$other,
				}
			}
		)*
		#[cfg(test)]
		const NUMBERS: &[(&str, &[(&str, i32)])] =
			&[$((stringify!($kind), &[(stringify!($other), 0), $((stringify!($name), $n)),*])),*];
	};
}

numbers! {
 Channel: Unknown => channel, channel_from {
 Body = 1, Head = 2, Expressions = 3, Eyes = 4, LeftHand = 5, RightHand = 6, Voice = 7, Speech = 8,
 }
	TimestampBasis: Unknown => timestamp_basis, timestamp_basis_from {
		UnixEpoch = 1,
		Monotonic = 2,
		SourceLocal = 3,
	}
	CoordinateSpace: Unknown => coordinate_space, coordinate_space_from {
		Camera = 1,
		NormalizedImage = 2,
		ModelLocal = 3,
		ModelWorld = 4,
		Vmc = 5,
		UNMotion = 6,
	}
	Handedness: Unknown => handedness, handedness_from {
		LeftHanded = 1,
		RightHanded = 2,
	}
	LengthUnit: Unknown => length_unit, length_unit_from {
		Meter = 1,
		Centimeter = 2,
		Millimeter = 3,
		Normalized = 4,
		ShoulderWidth = 5,
	}
	TrackingState: Unknown => tracking_state, tracking_state_from {
		Valid = 1,
		Partial = 2,
		Lost = 3,
		Recovering = 4,
		Stale = 5,
	}
	SampleState: Missing => sample_state, sample_state_from {
		Valid = 1,
		Inferred = 2,
		Held = 3,
		Decayed = 4,
		Fallback = 5,
	}
	MotionSourceKind: Unknown => motion_source_kind, motion_source_kind_from {
		WebcamPose = 1,
		ImagePose = 2,
		VideoPose = 3,
		VmcInput = 4,
		FaceId = 5,
		Manual = 6,
		Dummy = 7,
		Replay = 8,
	}
	HumanoidBone: Unknown => humanoid_bone, humanoid_bone_from {
		Hips = 1,
		Spine = 2,
		Chest = 3,
		UpperChest = 4,
		Neck = 5,
		Head = 6,
		LeftShoulder = 7,
		LeftUpperArm = 8,
		LeftLowerArm = 9,
		LeftHand = 10,
		RightShoulder = 11,
		RightUpperArm = 12,
		RightLowerArm = 13,
		RightHand = 14,
		LeftUpperLeg = 15,
		LeftLowerLeg = 16,
		LeftFoot = 17,
		LeftToes = 18,
		RightUpperLeg = 19,
		RightLowerLeg = 20,
		RightFoot = 21,
		RightToes = 22,
		LeftEye = 23,
		RightEye = 24,
		Jaw = 25,
	}
	Finger: Unknown => finger, finger_from {
		Thumb = 1,
		Index = 2,
		Middle = 3,
		Ring = 4,
		Little = 5,
	}
	SubjectKind: Unknown => subject_kind, subject_kind_from {
		Owner = 1,
		Companion = 2,
		Other = 3,
	}
	MouthOrigin: Unknown => mouth_origin, mouth_origin_from {
		Voice = 1,
		Speech = 2,
	}
	MouthState: Unknown => mouth_state, mouth_state_from {
		Active = 1,
		Silent = 2,
		Muted = 3,
	}
	Absence: Unknown => absence, absence_from {
		Occluded = 1,
		OutOfView = 2,
		Disabled = 3,
	}
}

const MAGIC: u32 = u32::from_le_bytes(MotionHeader::MAGIC);
const SCHEMA_NAME: &str = "UNMotionFrame";

pub fn encode(frame: &UNMotionFrame) -> Vec<u8> {
	encode_inner(frame, None)
}
pub fn encode_live(live: &LiveFrame) -> Vec<u8> {
	let ctrl = live.controls();
	encode_inner(
		live.frame(),
		Some(pb::Live {
			release: ctrl.release.iter().map(channel).collect(),
			lost: ctrl.lost.iter().map(channel).collect(),
		}),
	)
}
fn encode_inner(frame: &UNMotionFrame, live: Option<pb::Live>) -> Vec<u8> {
	let h = &frame.header;
	let hand = |hand: &HandMotion| pb::Hand {
		tracking_state: tracking_state(&hand.tracking_state),
		confidence: hand.confidence,
		wrist: hand.wrist.as_ref().map(transform),
		fingers: hand
			.fingers
			.iter()
			.map(|f| pb::FingerPose {
				finger: finger(&f.finger),
				joints: f.joints.iter().map(transform).collect(),
				confidence: f.confidence,
			})
			.collect(),
	};
	let metadata = &frame.metadata;
	pb::Frame {
		header: Some(pb::Header {
			magic: MAGIC,
			version_major: MotionHeader::VERSION_MAJOR.into(),
			version_minor: h.version_minor.into(),
			sequence: h.sequence,
			timestamp_basis: timestamp_basis(&h.timestamp_basis),
			capture_timestamp_ns: h.capture_timestamp_ns,
			frame_timestamp_ns: h.frame_timestamp_ns,
			processed_timestamp_ns: h.processed_timestamp_ns,
			coordinate_space: coordinate_space(&h.coordinate_space),
			handedness: handedness(&h.handedness),
			length_unit: length_unit(&h.length_unit),
			stream_id: h.stream_id.clone(),
			expected_dt_ns: h.expected_dt_ns,
		}),
		sources: frame
			.sources
			.iter()
			.map(|s| pb::Source {
				source_id: s.source_id.clone(),
				source_kind: motion_source_kind(&s.source_kind),
				display_name: s.display_name.clone(),
				confidence: s.confidence,
				latency_ns: s.latency_ns,
				state: tracking_state(&s.state),
			})
			.collect(),
		body: frame.body.as_ref().map(|b| pb::Body {
			tracking_state: tracking_state(&b.tracking_state),
			confidence: b.confidence,
			humanoid: b.humanoid.as_ref().map(|p| pb::Pose {
				root: p.root.as_ref().map(transform),
				bones: p
					.bones
					.iter()
					.map(|b| pb::Bone {
						bone: humanoid_bone(&b.bone),
						transform: Some(transform(&b.transform)),
						confidence: b.confidence,
						source_index: b.source_index.map(u32::from),
						state: sample_state(&b.state),
					})
					.collect(),
			}),
		}),
		face: frame.face.as_ref().map(|f| pb::Face {
			tracking_state: tracking_state(&f.tracking_state),
			confidence: f.confidence,
			head: f.head.as_ref().map(transform),
			expressions: f.expressions.iter().map(expression).collect(),
		}),
		eyes: frame.eyes.as_ref().map(|e| pb::Eyes {
			tracking_state: tracking_state(&e.tracking_state),
			confidence: e.confidence,
			left_gaze: e.left_gaze.as_ref().map(gaze),
			right_gaze: e.right_gaze.as_ref().map(gaze),
			combined_gaze: e.combined_gaze.as_ref().map(gaze),
			blink_left: e.blink_left,
			blink_right: e.blink_right,
		}),
		left_hand: frame.left_hand.as_ref().map(hand),
		right_hand: frame.right_hand.as_ref().map(hand),
		signals: frame.signals.iter().map(signal).collect(),
		metadata: Some(pb::Metadata {
			schema_name: if metadata.schema_name == SCHEMA_NAME {
				String::new()
			} else {
				metadata.schema_name.clone()
			},
			schema_version: metadata.schema_version.clone(),
			producer: metadata.producer.clone(),
			notes: metadata.notes.clone(),
			extensions: metadata
				.extensions
				.iter()
				.map(|e| pb::Extension {
					namespace: e.namespace.clone(),
					name: e.name.clone(),
					value: e.value.clone(),
				})
				.collect(),
		}),
		subject: (live.is_some() || frame.subject != Subject::default()).then(|| pb::Subject {
			kind: subject_kind(&frame.subject.kind),
			id: frame.subject.id.clone(),
		}),
		mouth: frame.mouth.as_ref().map(|m| {
			let [a, i, u, e, o] = m.vowels;
			pb::Mouth {
				origin: mouth_origin(&m.origin),
				state: mouth_state(&m.state),
				a,
				i,
				u,
				e,
				o,
				closed: m.closed,
				age_ns: m.age_ns,
			}
		}),
		sent_age_ns: frame.sent_age_ns,
		parts: (frame.parts != Parts::default()).then(|| {
			let part = |part: &PartInfo| {
				(*part != PartInfo::default()).then(|| pb::PartInfo {
					age_ns: part.age_ns,
					absence: part.absence.as_ref().map(absence),
					state: part.state.as_ref().map(sample_state),
				})
			};
			let parts = &frame.parts;
			pb::Parts {
				body: part(&parts.body),
				face: part(&parts.face),
				eyes: part(&parts.eyes),
				left_hand: part(&parts.left_hand),
				right_hand: part(&parts.right_hand),
			}
		}),
		sender_id: frame.sender_id.clone(),
		live,
	}
	.encode_to_vec()
}

fn transform(t: &TransformSample) -> pb::Transform {
	pb::Transform {
		translation: t.translation.map(vec3),
		rotation: t.rotation.map(quat),
		scale: t.scale.map(vec3),
		linear_velocity: t.linear_velocity.map(vec3),
		angular_velocity: t.angular_velocity.map(vec3),
	}
}

fn vec3(v: Vec3f) -> pb::Vec3 {
	pb::Vec3 { x: v.x, y: v.y, z: v.z }
}

fn quat(q: Quatf) -> pb::Quat {
	pb::Quat {
		x: q.x,
		y: q.y,
		z: q.z,
		w: q.w,
	}
}

fn gaze(g: &GazeSample) -> pb::Gaze {
	pb::Gaze {
		origin: g.origin.map(vec3),
		direction: Some(vec3(g.direction)),
		target: g.target.map(vec3),
		confidence: g.confidence,
		source_index: g.source_index.map(u32::from),
	}
}

fn expression(e: &ExpressionSample) -> pb::Expression {
	let arkit = ARKIT_EXPRESSIONS.binary_search(&e.name.as_str()).map_or(0, |i| i as i32 + 1);
	pb::Expression {
		arkit,
		name: if arkit == 0 { e.name.clone() } else { String::new() },
		value: e.value,
		confidence: e.confidence,
		source_index: e.source_index.map(u32::from),
		state: sample_state(&e.state),
	}
}

fn signal(s: &MotionSignal) -> pb::Signal {
	let mut signal = pb::Signal {
		name: s.name.clone(),
		confidence: s.confidence,
		source_index: s.source_index.map(u32::from),
		state: sample_state(&s.state),
		..Default::default()
	};
	match s.value {
		MotionSignalValue::Bool(v) => signal.flag = Some(v),
		MotionSignalValue::Scalar(v) => signal.scalar = Some(v),
		MotionSignalValue::Vec2(v) => signal.vec2 = Some(pb::Vec2 { x: v.x, y: v.y }),
		MotionSignalValue::Vec3(v) => signal.vec3 = Some(vec3(v)),
		MotionSignalValue::Quat(v) => signal.quat = Some(quat(v)),
		MotionSignalValue::Unknown => {}
	}
	signal
}

pub fn decode(payload: &[u8]) -> Result<UNMotionFrame, Error> {
	let frame = pb::Frame::decode(payload)?;
	if frame.live.is_some() {
		return Err(Error::Live("use decode_live for live input"));
	}
	unpack(frame)
}

pub fn decode_live(payload: &[u8]) -> Result<LiveFrame, Error> {
	let mut raw = pb::Frame::decode(payload)?;
	let ops = raw.live.take().ok_or(Error::Live("missing live envelope"))?;
	if raw.subject.is_none() {
		return Err(Error::Live("missing subject"));
	}
	let ctrl = Controls {
		release: ops.release.into_iter().map(channel_from).collect(),
		lost: ops.lost.into_iter().map(channel_from).collect(),
	};
	LiveFrame::new(unpack(raw)?, ctrl).map_err(Error::Live)
}

fn unpack(frame: pb::Frame) -> Result<UNMotionFrame, Error> {
	let invalid = |idx: Option<u32>| idx.is_some_and(|i| i > u16::MAX as u32);
	if frame
		.body
		.as_ref()
		.and_then(|b| b.humanoid.as_ref())
		.is_some_and(|p| p.bones.iter().any(|b| invalid(b.source_index)))
		|| frame
			.face
			.as_ref()
			.is_some_and(|f| f.expressions.iter().any(|e| invalid(e.source_index)))
		|| frame.eyes.as_ref().is_some_and(|e| {
			[&e.left_gaze, &e.right_gaze, &e.combined_gaze]
				.into_iter()
				.flatten()
				.any(|g| invalid(g.source_index))
		})
		|| frame.signals.iter().any(|s| invalid(s.source_index))
	{
		return Err(Error::NotAFrame);
	}

	// この形式はほとんどのバイト列を「空の項目」として読めてしまうので、印を確かめる。
	let h = frame
		.header
		.filter(|h| h.magic == MAGIC && h.version_major == u32::from(MotionHeader::VERSION_MAJOR))
		.ok_or(Error::NotAFrame)?;
	let metadata = frame.metadata.unwrap_or_default();
	let parts = frame.parts.unwrap_or_default();
	Ok(UNMotionFrame {
		header: MotionHeader {
			magic: MotionHeader::MAGIC,
			version_major: MotionHeader::VERSION_MAJOR,
			version_minor: h.version_minor.try_into().unwrap_or(u16::MAX),
			sequence: h.sequence,
			timestamp_basis: timestamp_basis_from(h.timestamp_basis),
			capture_timestamp_ns: h.capture_timestamp_ns,
			frame_timestamp_ns: h.frame_timestamp_ns,
			processed_timestamp_ns: h.processed_timestamp_ns,
			coordinate_space: coordinate_space_from(h.coordinate_space),
			handedness: handedness_from(h.handedness),
			length_unit: length_unit_from(h.length_unit),
			stream_id: h.stream_id,
			expected_dt_ns: h.expected_dt_ns,
		},
		sources: frame
			.sources
			.into_iter()
			.map(|s| MotionSourceInfo {
				source_id: s.source_id,
				source_kind: motion_source_kind_from(s.source_kind),
				display_name: s.display_name,
				confidence: s.confidence,
				latency_ns: s.latency_ns,
				state: tracking_state_from(s.state),
			})
			.collect(),
		body: frame.body.map(|b| BodyMotion {
			tracking_state: tracking_state_from(b.tracking_state),
			confidence: b.confidence,
			humanoid: b.humanoid.map(|p| HumanoidPose {
				root: p.root.map(transform_from),
				bones: p
					.bones
					.into_iter()
					.map(|b| BoneSample {
						bone: humanoid_bone_from(b.bone),
						transform: transform_from(b.transform.unwrap_or_default()),
						confidence: b.confidence,
						source_index: index_from(b.source_index),
						state: sample_state_from(b.state),
					})
					.collect(),
			}),
		}),
		face: frame.face.map(|f| FaceMotion {
			tracking_state: tracking_state_from(f.tracking_state),
			confidence: f.confidence,
			head: f.head.map(transform_from),
			expressions: f.expressions.into_iter().filter_map(expression_from).collect(),
		}),
		eyes: frame.eyes.map(|e| EyeMotion {
			tracking_state: tracking_state_from(e.tracking_state),
			confidence: e.confidence,
			left_gaze: e.left_gaze.and_then(gaze_from),
			right_gaze: e.right_gaze.and_then(gaze_from),
			combined_gaze: e.combined_gaze.and_then(gaze_from),
			blink_left: e.blink_left,
			blink_right: e.blink_right,
		}),
		left_hand: frame.left_hand.map(hand_from),
		right_hand: frame.right_hand.map(hand_from),
		signals: frame.signals.into_iter().map(signal_from).collect(),
		metadata: MotionMetadata {
			schema_name: if metadata.schema_name.is_empty() {
				SCHEMA_NAME.into()
			} else {
				metadata.schema_name
			},
			schema_version: metadata.schema_version,
			producer: metadata.producer,
			notes: metadata.notes,
			extensions: metadata
				.extensions
				.into_iter()
				.map(|e| MotionExtension {
					namespace: e.namespace,
					name: e.name,
					value: e.value,
				})
				.collect(),
		},
		subject: frame.subject.map_or_else(Subject::default, |s| Subject {
			kind: subject_kind_from(s.kind),
			id: s.id,
		}),
		mouth: frame.mouth.map(|m| MouthMotion {
			origin: mouth_origin_from(m.origin),
			state: mouth_state_from(m.state),
			vowels: [m.a, m.i, m.u, m.e, m.o],
			closed: m.closed,
			age_ns: m.age_ns,
		}),
		sent_age_ns: frame.sent_age_ns,
		parts: Parts {
			body: part_from(parts.body),
			face: part_from(parts.face),
			eyes: part_from(parts.eyes),
			left_hand: part_from(parts.left_hand),
			right_hand: part_from(parts.right_hand),
		},
		sender_id: frame.sender_id,
	})
}

fn index_from(index: Option<u32>) -> Option<u16> {
	index.and_then(|i| i.try_into().ok())
}

fn vec3_from(v: pb::Vec3) -> Vec3f {
	Vec3f { x: v.x, y: v.y, z: v.z }
}

fn quat_from(q: pb::Quat) -> Quatf {
	Quatf {
		x: q.x,
		y: q.y,
		z: q.z,
		w: q.w,
	}
}

fn transform_from(t: pb::Transform) -> TransformSample {
	TransformSample {
		translation: t.translation.map(vec3_from),
		rotation: t.rotation.map(quat_from),
		scale: t.scale.map(vec3_from),
		linear_velocity: t.linear_velocity.map(vec3_from),
		angular_velocity: t.angular_velocity.map(vec3_from),
	}
}

/// 向きの無い視線は、視線ではない。
fn gaze_from(g: pb::Gaze) -> Option<GazeSample> {
	Some(GazeSample {
		origin: g.origin.map(vec3_from),
		direction: vec3_from(g.direction?),
		target: g.target.map(vec3_from),
		confidence: g.confidence,
		source_index: index_from(g.source_index),
	})
}

/// 知らない番号だけの表情は、名前が分からないので除く。
fn expression_from(e: pb::Expression) -> Option<ExpressionSample> {
	let known = usize::try_from(e.arkit).ok().and_then(|i| ARKIT_EXPRESSIONS.get(i.checked_sub(1)?));
	Some(ExpressionSample {
		name: match known {
			Some(name) => (*name).into(),
			None => Some(e.name).filter(|n| !n.is_empty())?,
		},
		value: e.value,
		confidence: e.confidence,
		source_index: index_from(e.source_index),
		state: sample_state_from(e.state),
	})
}

fn hand_from(hand: pb::Hand) -> HandMotion {
	HandMotion {
		tracking_state: tracking_state_from(hand.tracking_state),
		confidence: hand.confidence,
		wrist: hand.wrist.map(transform_from),
		fingers: hand
			.fingers
			.into_iter()
			.map(|f| FingerPose {
				finger: finger_from(f.finger),
				joints: f.joints.into_iter().map(transform_from).collect(),
				confidence: f.confidence,
			})
			.collect(),
	}
}

fn signal_from(s: pb::Signal) -> MotionSignal {
	let value = s
		.flag
		.map(MotionSignalValue::Bool)
		.or(s.scalar.map(MotionSignalValue::Scalar))
		.or(s.vec2.map(|v| MotionSignalValue::Vec2(Vec2f { x: v.x, y: v.y })))
		.or(s.vec3.map(|v| MotionSignalValue::Vec3(vec3_from(v))))
		.or(s.quat.map(|q| MotionSignalValue::Quat(quat_from(q))));
	MotionSignal {
		name: s.name,
		value: value.unwrap_or(MotionSignalValue::Unknown),
		confidence: s.confidence,
		source_index: index_from(s.source_index),
		state: sample_state_from(s.state),
	}
}

fn part_from(part: Option<pb::PartInfo>) -> PartInfo {
	part.map_or_else(PartInfo::default, |p| PartInfo {
		age_ns: p.age_ns,
		absence: p.absence.map(absence_from),
		state: p.state.map(sample_state_from),
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::collections::BTreeMap;

	/// 名前ごとの中身。`message` は欄の並び、`enum` は番号の並び。
	type Blocks = BTreeMap<String, Vec<String>>;

	/// `.proto` を読む。このファイルの書き方 (1行に1つ) だけを扱う。
	fn proto() -> (Blocks, Blocks) {
		let (mut messages, mut enums) = (Blocks::new(), Blocks::new());
		let mut current: Option<(bool, String)> = None;
		for line in include_str!("../proto/un_motion_frame_v2.proto").lines() {
			let line = line.split("//").next().unwrap().trim();
			let words: Vec<_> = line.split_whitespace().collect();
			match (words.as_slice(), &current) {
				([kind @ ("message" | "enum"), name, "{"], None) => {
					current = Some((*kind == "message", name.to_string()));
					let blocks = if *kind == "message" { &mut messages } else { &mut enums };
					assert!(blocks.insert(name.to_string(), Vec::new()).is_none(), "{name} twice");
				}
				(["}"], Some(_)) => current = None,
				([], _) | (["syntax" | "package", ..], None) => {}
				(_, Some((message, name))) => {
					let blocks = if *message { &mut messages } else { &mut enums };
					let entry = line.strip_suffix(';').expect(line);
					blocks.get_mut(name).unwrap().push(entry.to_string());
				}
				_ => panic!("{line}"),
			}
		}
		(messages, enums)
	}

	#[test]
	fn messages_match_the_proto_file() {
		let (messages, enums) = proto();
		let mut ours = Blocks::new();
		let source = include_str!("wire.rs");
		let source = &source[source.find("mod pb {").unwrap()..source.find("macro_rules!").unwrap()];
		for block in source.split("pub struct ").skip(1) {
			let (name, body) = block.split_once(" {").unwrap();
			let fields = body
				.split("#[prost(")
				.skip(1)
				.map(|field| {
					let (attribute, rest) = field.split_once(")]").unwrap();
					let rust = rest.split_once("pub ").unwrap().1.split_once(',').unwrap().0;
					format!("{attribute} {rust}")
				})
				.collect();
			ours.insert(name.to_string(), fields);
		}
		let expected: Blocks = messages
			.iter()
			.map(|(name, fields)| {
				let fields = fields.iter().map(|field| {
					let (field, tag) = field.split_once(" = ").unwrap();
					let mut words: Vec<_> = field.split(' ').collect();
					let (name, kind) = (words.pop().unwrap(), words.pop().unwrap());
					let message = messages.contains_key(kind);
					let label = words.pop().or(message.then_some("optional"));
					let (wire, rust) = match kind {
						"float" => (kind, "f32"),
						"bool" => (kind, "bool"),
						"string" => (kind, "String"),
						"uint32" | "fixed32" => (kind, "u32"),
						"uint64" | "fixed64" => (kind, "u64"),
						_ if message => ("message", kind),
						_ => {
							assert!(enums.contains_key(kind), "{kind}");
							("int32", "i32")
						}
					};
					match label {
						None => format!("{wire}, tag = \"{tag}\" {name}: {rust}"),
						Some("optional") => format!("{wire}, optional, tag = \"{tag}\" {name}: Option<{rust}>"),
						Some("repeated") => format!("{wire}, repeated, tag = \"{tag}\" {name}: Vec<{rust}>"),
						Some(other) => panic!("{other}"),
					}
				});
				(name.clone(), fields.collect())
			})
			.collect();
		assert_eq!(ours, expected);
	}

	#[test]
	fn numbers_match_the_proto_file() {
		let upper = |name: &str| {
			let mut out = String::new();
			let mut before = '_';
			for c in name.chars() {
				if c.is_ascii_uppercase() && before.is_ascii_lowercase() {
					out.push('_');
				}
				out.push(c.to_ascii_uppercase());
				before = c;
			}
			out
		};
		let row = |kind: &str, name: &str, n: usize| format!("{}_{} = {n}", upper(kind), upper(name));
		let mut ours: Blocks = NUMBERS
			.iter()
			.map(|(kind, rows)| {
				(
					kind.to_string(),
					rows.iter().map(|(name, n)| row(kind, name, *n as usize)).collect(),
				)
			})
			.collect();
		let arkit = ["Unknown"].iter().chain(&ARKIT_EXPRESSIONS).enumerate();
		ours.insert(
			"ArkitExpression".into(),
			arkit.map(|(n, name)| row("ArkitExpression", name, n)).collect(),
		);
		assert_eq!(ours, proto().1);
		// 書く時に二分探索で番号を引く。
		assert!(ARKIT_EXPRESSIONS.is_sorted());
	}
}
