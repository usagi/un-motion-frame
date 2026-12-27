//! python -B docs/check_f1.py --json | cargo run --example f1
use serde_json::{Value as J, json};
use un_motion_frame::{
	live::{Channel::*, *},
	*,
};
use un_motion_frame_zenoh::{decode_live, encode_live};

fn main() {
	let cases: J = serde_json::from_reader(std::io::stdin()).unwrap();
	let mut steps = 0;
	let guest = Subject {
		kind: SubjectKind::Companion,
		id: Some("1".into()),
	};
	for case in cases.as_array().unwrap() {
		let mut me = Receiver::new(16);
		let mut other = Receiver::new(16);
		let allowed = if case["pinned"]["me/voice"] == "mic" {
			&[Head, Speech][..]
		} else {
			&CHANNELS[..]
		};
		me.allow("local", Subject::default(), allowed).unwrap();
		me.allow("mic", Subject::default(), &[Voice]).unwrap();
		other.allow("local", guest.clone(), &CHANNELS).unwrap();
		for pair in case["steps"].as_array().unwrap() {
			steps += 1;
			let e = &pair[0];
			let t = e["t"].as_u64().unwrap() * 1_000_000;
			me.advance(t).unwrap();
			other.advance(t).unwrap();
			let mut f = UNMotionFrame::new(e["seq"].as_u64().unwrap());
			f.header.stream_id = Some(e["stream"].as_str().unwrap().into());
			f.header.expected_dt_ns = Some(e["period"].as_u64().unwrap() * 1_000_000);
			f.sender_id = Some(e["sender"].as_str().unwrap().into());
			f.subject = match e["subject"].as_str().unwrap() {
				"owner" => Subject::default(),
				"companion:1" => guest.clone(),
				"companion:" => Subject {
					kind: SubjectKind::Companion,
					id: None,
				},
				_ => Subject {
					kind: SubjectKind::Unknown,
					id: None,
				},
			};
			let mut ctl = Controls::default();
			let c = match e["channel"].as_str().unwrap() {
				"head" => Head,
				"speech" => Speech,
				_ => Voice,
			};
			let state = e["state"].as_str().unwrap();
			match state {
				"release" => ctl.release.push(c),
				"lost" | "absence" | "missing" => ctl.lost.push(c),
				"empty" | "held" | "fallback" | "stale" | "decayed" => {}
				_ if c == Head => {
					f.face = Some(FaceMotion {
						tracking_state: TrackingState::Valid,
						confidence: 1.,
						expressions: vec![],
						head: Some(TransformSample {
							rotation: None,
							translation: Some(Vec3f { x: 1., y: 0., z: 0. }),
							scale: None,
							linear_velocity: None,
							angular_velocity: None,
						}),
					})
				}
				_ => {
					f.mouth = Some(MouthMotion {
						origin: if c == Voice { MouthOrigin::Voice } else { MouthOrigin::Speech },
						state: match state {
							"silent" => MouthState::Silent,
							"muted" => MouthState::Muted,
							_ => MouthState::Active,
						},
						vowels: [e["value"].as_f64().unwrap() as f32, 0., 0., 0., 0.],
						closed: 0.,
						age_ns: Some(e["age"].as_u64().unwrap() * 1_000_000),
					})
				}
			}
			if !e["live"].as_bool().unwrap() {
				assert!(decode_live(&un_motion_frame_zenoh::encode_frame(&f).unwrap()).is_err());
			} else if let Ok(v) = LiveFrame::new(f, ctl) {
				let v = decode_live(&encode_live(&v)).unwrap();
				let rx = if v.frame().subject == guest { &mut other } else { &mut me };
				let _ = rx.receive(t, e["route"].as_str().unwrap(), &v);
			}
			let mut snapshot = json!({});
			for (name, rx) in [("guest", &other), ("me", &me)] {
				for (c, label, key) in [
					(Voice, "voice", Item::Mouth),
					(Speech, "speech", Item::Mouth),
					(Head, "head", Item::Head),
				] {
					if let Some(o) = rx.selected(c) {
						let value = rx.get(c, &key).map(|(_, v)| match &v.value {
							Value::Mouth(m) => m.vowels[0] as i32,
							Value::Head(_) => 1,
							_ => unreachable!(),
						});
						snapshot[format!("{name}/{label}")] = json!([o.route, o.sender, value]);
					}
				}
			}
			assert_eq!(snapshot, pair[1], "{} at {t}", case["name"]);
		}
	}
	assert!(steps > 0);
	println!("{steps} projection steps matched");
}
