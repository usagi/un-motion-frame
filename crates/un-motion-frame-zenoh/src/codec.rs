use un_motion_frame::UNMotionFrame;

use crate::{Error, wire};

/// `UNMotionFrame` を版2 の形 (Protocol Buffers) で書く。形は `proto/un_motion_frame_v2.proto`。
///
/// 項目を番号で表すので、後の版で項目が増えても、古い受け手は知らない番号を飛ばして読める。
pub fn encode_frame(frame: &UNMotionFrame) -> Result<Vec<u8>, Error> {
	if frame.header.magic != *b"UNMF" || frame.header.version_major != 2 {
		return Err(Error::NotAFrame);
	}
	Ok(wire::encode(frame))
}

/// 版2 の形を `UNMotionFrame` として読む。
///
/// この版の知らない骨・指・信号は取り除いて返す。
pub fn decode_frame(payload: &[u8]) -> Result<UNMotionFrame, Error> {
	let mut frame = wire::decode(payload)?;
	frame.tidy();
	Ok(frame)
}

#[cfg(test)]
mod tests {
	use super::*;
	use un_motion_frame::{MotionSourceInfo, MotionSourceKind, TrackingState};

	#[test]
	fn encode_then_decode_preserves_frame() {
		let mut frame = UNMotionFrame::new(11);
		frame.header.stream_id = Some("stream-A".to_string());
		frame.header.expected_dt_ns = Some(33_333_333);
		frame.sources.push(MotionSourceInfo {
			source_id: "vmc:Waidayo".to_string(),
			source_kind: MotionSourceKind::VmcInput,
			display_name: Some("Waidayo".to_string()),
			confidence: 1.0,
			latency_ns: None,
			state: TrackingState::Valid,
		});

		let payload = encode_frame(&frame).expect("encode ok");
		let decoded = decode_frame(&payload).expect("decode ok");

		assert_eq!(decoded, frame);
	}
}
