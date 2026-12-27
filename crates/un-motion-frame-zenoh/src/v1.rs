//! 版1 (`un-motion-frame-zenoh` 1.x) だけを話す相手との橋。
//!
//! 版1 は項目名の無い並びなので、項目の数と順番を変えられない。この並びには二度と足さない。
//! 中の型 (`BodyMotion` など) に項目を足す時は、版1 用の型をここへ写してから足す。

use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use un_motion_frame::*;

use crate::Error;

/// 版1 で、マイクの声の口を表す名前。あ・い・う・え・お・閉じ。6つそろって1つの口。
pub const MIC_EXPRESSIONS: [&str; 6] = ["UNMic_A", "UNMic_I", "UNMic_U", "UNMic_E", "UNMic_O", "UNMic_Close"];
/// 版1 で、読み上げの声の口を表す名前。
pub const SPEECH_EXPRESSIONS: [&str; 6] = [
	"UNSpeech_A",
	"UNSpeech_I",
	"UNSpeech_U",
	"UNSpeech_E",
	"UNSpeech_O",
	"UNSpeech_Close",
];

/// 版1 の送り手の識別子は、拡張の欄に入れる。古い受け手は無視する。
pub(crate) const SENDER: (&str, &str) = ("un-motion-frame", "sender_id");

#[derive(Serialize, Deserialize)]
struct Frame<'a> {
	header: MotionHeader,
	sources: Cow<'a, [MotionSourceInfo]>,
	body: Option<Cow<'a, BodyMotion>>,
	face: Option<Cow<'a, FaceMotion>>,
	eyes: Option<Cow<'a, EyeMotion>>,
	left_hand: Option<Cow<'a, HandMotion>>,
	right_hand: Option<Cow<'a, HandMotion>>,
	signals: Cow<'a, [MotionSignal]>,
	metadata: MotionMetadata,
}

/// 版1 の形で書く。本人でない体は `None`。版1 には誰の体かを書く所が無く、本人が動いてしまうため。
pub fn encode_frame_v1(frame: &UNMotionFrame) -> Result<Option<Vec<u8>>, Error> {
	if frame.subject.kind != SubjectKind::Owner {
		return Ok(None);
	}
	let frame = &*speakable(frame);
	let mut header = frame.header.clone();
	(header.version_major, header.version_minor) = (1, 1);
	if header.length_unit == LengthUnit::ShoulderWidth {
		header.length_unit = LengthUnit::Normalized;
	}
	let mut metadata = frame.metadata.clone();
	metadata.schema_version = "1.1.0".into();
	metadata.extensions.retain(|e| (e.namespace.as_str(), e.name.as_str()) != SENDER);
	if let Some(id) = &frame.sender_id {
		metadata.extensions.push(MotionExtension {
			namespace: SENDER.0.into(),
			name: SENDER.1.into(),
			value: id.clone(),
		});
	}
	let hand = |hand: &HandMotion| {
		let mut hand = hand.clone();
		turn_fingers(&mut hand, header.coordinate_space);
		Cow::Owned(hand)
	};
	let (left_hand, right_hand) = (frame.left_hand.as_ref().map(hand), frame.right_hand.as_ref().map(hand));
	let payload = rmp_serde::to_vec(&Frame {
		header,
		sources: Cow::Borrowed(&frame.sources),
		body: frame.body.as_ref().map(Cow::Borrowed),
		face: face_with_mouth(frame),
		eyes: frame.eyes.as_ref().map(Cow::Borrowed),
		left_hand,
		right_hand,
		signals: Cow::Borrowed(&frame.signals),
		metadata,
	})?;
	Ok(Some(payload))
}

/// 指の回転を、版1 の軸と版2 の軸の間で移す。どちら向きも同じ計算。
///
/// 版1 の `UNMotion` の指だけは、x と y の符号が体と逆の軸で流れていた。版2 は体と同じ軸を使う。
pub(crate) fn turn_fingers(hand: &mut HandMotion, space: CoordinateSpace) {
	if space != CoordinateSpace::UNMotion {
		return;
	}
	let joints = hand.fingers.iter_mut().flat_map(|f| &mut f.joints);
	for rotation in joints.filter_map(|j| j.rotation.as_mut()) {
		(rotation.x, rotation.y) = (-rotation.x, -rotation.y);
	}
}

/// 版1 の視線は、送り手によって正面が -Z だった。目は後ろを向かないので、前後だけを正面へそろえる。
pub(crate) fn face_forward(eyes: &mut EyeMotion, space: CoordinateSpace) {
	if space != CoordinateSpace::UNMotion {
		return;
	}
	for gaze in [&mut eyes.left_gaze, &mut eyes.right_gaze, &mut eyes.combined_gaze]
		.into_iter()
		.flatten()
	{
		gaze.direction.z = gaze.direction.z.abs();
	}
}

/// `JawOpen` や `arkit:jawOpen` を、正式な名前 `jawOpen` へ直す。同じ名前が重なれば後の物を残す。
pub(crate) fn use_official_names(expressions: &mut Vec<ExpressionSample>) {
	let key = |name: &str| -> String {
		let letters = name.chars().filter(char::is_ascii_alphanumeric);
		letters.map(|c| c.to_ascii_lowercase()).collect()
	};
	let mut renamed = false;
	for e in expressions.iter_mut() {
		let name = e.name.strip_prefix("arkit:").unwrap_or(&e.name);
		if name.contains(':') || ARKIT_EXPRESSIONS.binary_search(&e.name.as_str()).is_ok() {
			continue;
		}
		let wanted = key(name);
		if let Some(official) = ARKIT_EXPRESSIONS.iter().find(|n| n.eq_ignore_ascii_case(&wanted)) {
			e.name = (*official).into();
			renamed = true;
		}
	}
	if renamed {
		let mut seen = std::collections::HashSet::new();
		expressions.reverse();
		expressions.retain(|e| seen.insert(e.name.clone()));
		expressions.reverse();
	}
}

/// 版1 の相手が知らない名前を除く。1つでも残ると、相手はフレーム全体を読めない。
fn speakable(frame: &UNMotionFrame) -> Cow<'_, UNMotionFrame> {
	let pose = frame.body.as_ref().and_then(|b| b.humanoid.as_ref());
	let face = frame.face.as_ref().map(|f| f.expressions.as_slice()).unwrap_or_default();
	let unknown = pose.is_some_and(|p| p.bones.iter().any(|b| b.bone == HumanoidBone::Unknown))
		|| [&frame.left_hand, &frame.right_hand]
			.into_iter()
			.flatten()
			.any(|h| h.fingers.iter().any(|f| f.finger == Finger::Unknown))
		|| frame.signals.iter().any(|s| s.value == MotionSignalValue::Unknown);
	let fallback = pose.is_some_and(|p| p.bones.iter().any(|b| b.state == SampleState::Fallback))
		|| face.iter().any(|e| e.state == SampleState::Fallback)
		|| frame.signals.iter().any(|s| s.state == SampleState::Fallback);
	if !unknown && !fallback {
		return Cow::Borrowed(frame);
	}
	let mut frame = frame.clone();
	frame.tidy();
	let bones = frame
		.body
		.iter_mut()
		.flat_map(|b| &mut b.humanoid)
		.flat_map(|p| &mut p.bones)
		.map(|b| &mut b.state);
	let face = frame.face.iter_mut().flat_map(|f| &mut f.expressions).map(|e| &mut e.state);
	let signals = frame.signals.iter_mut().map(|s| &mut s.state);
	for state in bones.chain(face).chain(signals).filter(|s| **s == SampleState::Fallback) {
		*state = SampleState::Held;
	}
	Cow::Owned(frame)
}

fn face_with_mouth(frame: &UNMotionFrame) -> Option<Cow<'_, FaceMotion>> {
	let face = frame.face.as_ref();
	let mouth = frame.mouth.as_ref().and_then(|m| match m.origin {
		MouthOrigin::Voice => Some((m, MIC_EXPRESSIONS)),
		MouthOrigin::Speech => Some((m, SPEECH_EXPRESSIONS)),
		MouthOrigin::Unknown => None,
	});
	let Some((mouth, names)) = mouth else {
		return face.map(Cow::Borrowed);
	};
	let mut mouth = mouth.clone();
	mouth.tidy();
	// 見失った顔の古い頭と表情を、口のために生き返らせない。
	let mut face = face
		.filter(|f| f.tracking_state != TrackingState::Lost)
		.cloned()
		.unwrap_or(FaceMotion {
			tracking_state: TrackingState::Valid,
			confidence: 1.,
			head: None,
			expressions: Vec::new(),
		});
	face.expressions.retain(|e| !names.contains(&e.name.as_str()));
	for (name, value) in names.into_iter().zip(mouth.vowels.into_iter().chain([mouth.closed])) {
		face.expressions.push(ExpressionSample {
			name: name.into(),
			value,
			confidence: 1.,
			source_index: None,
			state: SampleState::Valid,
		});
	}
	Some(Cow::Owned(face))
}

/// 版1 を読み、版2 の形にする。
///
/// 口の6つの名前がそろっていれば `mouth` へ移し、指の軸、視線の前後、表情の名前も版2 の決まりへ直す。
/// 声と読み上げの口が両方あれば、声を採る。
pub fn decode_frame_v1(payload: &[u8]) -> Result<UNMotionFrame, Error> {
	let v1: Frame<'static> = rmp_serde::from_slice(payload)?;
	let mut header = v1.header;
	(header.version_major, header.version_minor) = (MotionHeader::VERSION_MAJOR, MotionHeader::VERSION_MINOR);
	let mut metadata = v1.metadata;
	metadata.schema_version = MotionMetadata::default().schema_version;
	let sender = metadata
		.extensions
		.iter()
		.position(|e| (e.namespace.as_str(), e.name.as_str()) == SENDER);
	let sender_id = sender.map(|i| metadata.extensions.remove(i).value);
	let mut frame = UNMotionFrame {
		header,
		sources: v1.sources.into_owned(),
		body: v1.body.map(Cow::into_owned),
		face: v1.face.map(Cow::into_owned),
		eyes: v1.eyes.map(Cow::into_owned),
		left_hand: v1.left_hand.map(Cow::into_owned),
		right_hand: v1.right_hand.map(Cow::into_owned),
		signals: v1.signals.into_owned(),
		metadata,
		subject: Subject::default(),
		mouth: None,
		sent_age_ns: None,
		parts: Parts::default(),
		sender_id,
	};
	for hand in [&mut frame.left_hand, &mut frame.right_hand].into_iter().flatten() {
		turn_fingers(hand, frame.header.coordinate_space);
	}
	if let Some(eyes) = &mut frame.eyes {
		face_forward(eyes, frame.header.coordinate_space);
	}
	if let Some(face) = &mut frame.face {
		use_official_names(&mut face.expressions);
		frame.mouth =
			take_mouth(face, MIC_EXPRESSIONS, MouthOrigin::Voice).or_else(|| take_mouth(face, SPEECH_EXPRESSIONS, MouthOrigin::Speech));
		// 口を運ぶためだけに作られた顔。
		if frame.mouth.is_some() && face.head.is_none() && face.expressions.is_empty() {
			frame.face = None;
		}
	}
	frame.tidy();
	Ok(frame)
}

pub(crate) fn take_mouth(face: &mut FaceMotion, names: [&str; 6], origin: MouthOrigin) -> Option<MouthMotion> {
	let mut values = [0.; 6];
	for (value, name) in values.iter_mut().zip(names) {
		*value = face.expressions.iter().find(|e| e.name == name && e.value.is_finite())?.value;
	}
	face.expressions.retain(|e| !names.contains(&e.name.as_str()));
	let [a, i, u, e, o, closed] = values;
	Some(MouthMotion {
		origin,
		state: if values.iter().any(|v| *v > 0.) {
			MouthState::Active
		} else {
			MouthState::Silent
		},
		vowels: [a, i, u, e, o],
		closed,
		age_ns: None,
	})
}
