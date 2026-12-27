//! Offline migration only. No discovery, file replacement or assignment to a live target.
use crate::{Error, v1::*};
use un_motion_frame::{live::*, *};

const LIMIT: usize = 16 * 1024 * 1024;

#[derive(Debug)]
pub struct Imported {
	pub frame: UNMotionFrame,
	/// If both legacy mouth groups were present, publish this on a separate series.
	pub separate_speech: Option<MouthMotion>,
	pub original_version: String,
	pub original_sender: Option<String>,
	pub cleared_indices: usize,
	pub renamed_or_merged: bool,
	pub corrected_gaze: bool,
}
impl Imported {
	/// Emit both legacy mouth groups without repeating the pose on the secondary stream.
	pub fn replay_all(
		&self,
		subject: Subject,
		sender: &str,
		stream: &str,
		speech_stream: &str,
		sequence: u64,
	) -> Result<Vec<LiveFrame>, Error> {
		let primary = self.replay(subject, sender, stream, sequence)?;
		let Some(m) = &self.separate_speech else { return Ok(vec![primary]) };
		if stream == speech_stream {
			return Err(error("speech requires an independent stream"));
		}
		let mut speech = UNMotionFrame::new(sequence);
		speech.header = primary.frame().header.clone();
		speech.header.stream_id = Some(speech_stream.into());
		speech.subject = primary.frame().subject.clone();
		speech.sender_id = Some(sender.into());
		speech.mouth = Some(m.clone());
		Ok(vec![primary, LiveFrame::new(speech, Controls::default()).map_err(Error::Live)?])
	}
	/// Replay must explicitly assign a subject, session and series. Never reuse recorded timing as live age.
	pub fn replay(&self, subject: Subject, sender: &str, stream: &str, sequence: u64) -> Result<LiveFrame, Error> {
		if self.original_sender.as_deref() == Some(sender) {
			return Err(error("recording sender cannot be reused"));
		}
		let mut f = self.frame.clone();
		f.subject = subject;
		f.sender_id = Some(sender.into());
		f.header.stream_id = Some(stream.into());
		f.header.sequence = sequence;
		f.header.timestamp_basis = TimestampBasis::Unknown;
		f.header.capture_timestamp_ns = 0;
		f.header.processed_timestamp_ns = 0;
		f.sent_age_ns = None;
		for p in [
			&mut f.parts.body,
			&mut f.parts.face,
			&mut f.parts.eyes,
			&mut f.parts.left_hand,
			&mut f.parts.right_hand,
		] {
			p.age_ns = None
		}
		if let Some(m) = &mut f.mouth {
			m.age_ns = None
		}
		LiveFrame::new(f, Controls::default()).map_err(Error::Live)
	}
}
fn error(s: impl ToString) -> Error {
	Error::Asset(s.to_string())
}
pub fn json(bytes: &[u8]) -> Result<Imported, Error> {
	if bytes.len() > LIMIT {
		return Err(error("asset too large"));
	}
	let raw: serde_json::Value = serde_json::from_slice(bytes).map_err(error)?;
	if !raw["metadata"]["schema_version"].is_string() || raw.get("live").is_some() {
		return Err(error("missing metadata or live command"));
	}
	validate_states(&raw)?;
	normalize(serde_json::from_value(raw).map_err(error)?)
}
fn validate_states(v: &serde_json::Value) -> Result<(), Error> {
	if (v["header"]["version_major"] != 1 || v["header"]["version_minor"] != 0)
		&& v["face"]["expressions"]
			.as_array()
			.is_some_and(|a| a.iter().any(|e| e.get("state").is_none()))
	{
		return Err(error("missing expression state"));
	}
	Ok(())
}
pub fn json_lines(input: &str) -> Result<Vec<Imported>, Error> {
	input
		.lines()
		.enumerate()
		.map(|(n, line)| json(line.as_bytes()).map_err(|e| error(format!("line {}: {e}", n + 1))))
		.collect()
}
/// A legacy tuple, or a named MessagePack record (same normalized semantics).
pub fn message_pack(bytes: &[u8]) -> Result<Imported, Error> {
	if bytes.len() > LIMIT {
		return Err(error("asset too large"));
	}
	let mut input = std::io::Cursor::new(bytes);
	let f = if matches!(bytes.first(), Some(0x80..=0x8f | 0xde | 0xdf)) {
		let v: serde_json::Value = rmp_serde::from_read(&mut input)?;
		if !v["metadata"]["schema_version"].is_string() || v.get("live").is_some() {
			return Err(error("missing metadata or live command"));
		}
		validate_states(&v)?;
		serde_json::from_value(v).map_err(error)?
	} else {
		let f: UNMotionFrame = rmp_serde::from_read(&mut input)?;
		if f.header.version_major != 1 {
			return Err(error("expected legacy tuple"));
		}
		f
	};
	if input.position() != bytes.len() as u64 {
		return Err(error("trailing payload"));
	}
	normalize(f)
}
pub fn recording(mut data: &[u8]) -> Result<Vec<Imported>, Error> {
	let mut out = Vec::new();
	while !data.is_empty() {
		let offset = out.len();
		let (prefix, rest) = data
			.split_at_checked(4)
			.ok_or_else(|| error(format!("record {offset}: short length")))?;
		let len = u32::from_le_bytes(prefix.try_into().unwrap()) as usize;
		if len > LIMIT {
			return Err(error(format!("record {offset}: too large")));
		}
		let (bytes, tail) = rest
			.split_at_checked(len)
			.ok_or_else(|| error(format!("record {offset}: truncated")))?;
		out.push(message_pack(bytes).map_err(|e| error(format!("record {offset}: {e}")))?);
		data = tail;
	}
	Ok(out)
}

fn mouth(face: &mut FaceMotion, names: [&str; 6], origin: MouthOrigin) -> Result<Option<MouthMotion>, Error> {
	let entries = &face.expressions;
	if !entries.iter().any(|e| names.contains(&e.name.as_str())) {
		return Ok(None);
	}
	if names.iter().any(|n| entries.iter().filter(|e| e.name == *n).count() != 1)
		|| !matches!(
			face.tracking_state,
			TrackingState::Valid | TrackingState::Partial | TrackingState::Recovering
		)
		|| !(face.confidence > 0. && face.confidence <= 1.)
		|| entries
			.iter()
			.filter(|e| names.contains(&e.name.as_str()))
			.any(|e| !matches!(e.state, SampleState::Valid | SampleState::Inferred) || !(e.confidence > 0. && e.confidence <= 1.))
	{
		return Err(error("ambiguous legacy mouth"));
	}
	take_mouth(face, names, origin)
		.filter(valid_weights)
		.map(Some)
		.ok_or_else(|| error("invalid weights"))
}

/// Accept already decoded container frames only when the loader preserved the original header.
pub fn normalize(mut f: UNMotionFrame) -> Result<Imported, Error> {
	let original_version = f.metadata.schema_version.clone();
	if f.header.version_major == 1 && (f.parts != Parts::default() || f.sent_age_ns.is_some() || f.sender_id.is_some()) {
		return Err(error("mixed version fields"));
	}
	let mut original_sender = f.sender_id.take();
	let mut corrected_gaze = false;
	let mut separate_speech = None;
	let mut renamed_or_merged = false;
	if f.header.magic != MotionHeader::MAGIC || f.metadata.schema_name != "UNMotionFrame" {
		return Err(error("wrong frame type"));
	}
	match (f.header.version_major, f.header.version_minor, original_version.as_str()) {
		(1, 0, "1.0.0") | (1, 1, "1.1.0") => {
			if f.subject != Subject::default() || f.mouth.is_some() {
				return Err(error("mixed version fields"));
			}
			if f.header.coordinate_space == CoordinateSpace::Unknown {
				return Err(error("unknown legacy space"));
			}
			if f.header.coordinate_space == CoordinateSpace::UNMotion {
				f.header.handedness = Handedness::LeftHanded;
				for h in [&mut f.left_hand, &mut f.right_hand].into_iter().flatten() {
					turn_fingers(h, f.header.coordinate_space)
				}
				if let Some(e) = &mut f.eyes {
					corrected_gaze = [&e.left_gaze, &e.right_gaze, &e.combined_gaze]
						.into_iter()
						.flatten()
						.any(|g| g.direction.z < 0.);
					face_forward(e, f.header.coordinate_space);
				}
			}
			for e in &f.metadata.extensions {
				if (e.namespace.as_str(), e.name.as_str()) == SENDER && original_sender.replace(e.value.clone()).is_some() {
					return Err(error("duplicate sender"));
				}
			}
			f.metadata.extensions.retain(|e| (e.namespace.as_str(), e.name.as_str()) != SENDER);
			if let Some(face) = &mut f.face {
				if face.expressions.iter().any(|e| {
					(MIC_EXPRESSIONS.contains(&e.name.as_str()) || SPEECH_EXPRESSIONS.contains(&e.name.as_str()))
						&& e.source_index.is_some_and(|i| {
							!f.sources.get(usize::from(i)).is_some_and(|s| {
								matches!(s.state, TrackingState::Valid | TrackingState::Partial | TrackingState::Recovering)
									&& s.confidence > 0.
									&& s.confidence <= 1.
							})
						})
				}) {
					return Err(error("invalid source for legacy mouth"));
				}
				let a = mouth(face, MIC_EXPRESSIONS, MouthOrigin::Voice)?;
				let b = mouth(face, SPEECH_EXPRESSIONS, MouthOrigin::Speech)?;
				if a.is_some() {
					f.mouth = a;
					separate_speech = b
				} else {
					f.mouth = b
				}
				let before = face.expressions.clone();
				use_official_names(&mut face.expressions);
				let mut seen = std::collections::HashSet::new();
				face.expressions.reverse();
				face.expressions.retain(|e| seen.insert(e.name.clone()));
				face.expressions.reverse();
				renamed_or_merged = before != face.expressions;
				if f.mouth.is_some() && face.head.is_none() && face.expressions.is_empty() {
					f.face = None
				}
			}
		}
		(2, 0, "2.0.0-draft.1" | "2.0.0-draft.2" | "2.0.0") => {}
		_ => {
			return Err(error(format!(
				"ambiguous header {}.{} vs {original_version}",
				f.header.version_major, f.header.version_minor
			)));
		}
	}
	let n = f.sources.len();
	let mut cleared_indices = 0;
	visit_indices(&mut f, |index| -> Result<(), Error> {
		if index.is_some_and(|i| i as usize >= n) {
			*index = None;
			cleared_indices += 1
		}
		Ok(())
	})?;
	f.header.version_major = 2;
	f.header.version_minor = 0;
	f.metadata.schema_version = MotionMetadata::default().schema_version;
	Ok(Imported {
		frame: f,
		original_version,
		original_sender,
		separate_speech,
		cleared_indices,
		renamed_or_merged,
		corrected_gaze,
	})
}
