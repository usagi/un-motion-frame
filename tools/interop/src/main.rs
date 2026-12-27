//! Isolated interoperability probe. Read a disposable pairing code from stdin.
use std::{
	net::SocketAddr,
	thread::sleep,
	time::{Duration, Instant},
};
use un_motion_frame::{
	live::{Channel, Controls, LiveFrame},
	*,
};
use un_motion_frame_zenoh::{
	decode_live, encode_live,
	lan::{Code, Pass, connect_to, listen_at},
	local::{Lan, open_lan},
};
fn head(n: u64) -> UNMotionFrame {
	let mut f = UNMotionFrame::new(n);
	let a = 6f32.to_radians();
	f.body = Some(BodyMotion {
		tracking_state: TrackingState::Valid,
		confidence: 1.,
		humanoid: Some(HumanoidPose {
			root: None,
			bones: vec![BoneSample {
				bone: HumanoidBone::Head,
				transform: TransformSample {
					rotation: Some(Quatf {
						x: 0.,
						y: a.sin(),
						z: 0.,
						w: a.cos(),
					}),
					translation: None,
					scale: None,
					linear_velocity: None,
					angular_velocity: None,
				},
				confidence: 1.,
				source_index: None,
				state: SampleState::Valid,
			}],
		}),
	});
	f
}
fn sample(run: u64, step: u64) -> LiveFrame {
	let mut frame = if step % 3 == 2 { UNMotionFrame::new(step) } else { head(step) };
	frame.sender_id = Some(format!("instance-{run}"));
	frame.header.coordinate_space = CoordinateSpace::UNMotion;
	let mut ctrl = Controls::default();
	if step % 3 == 2 {
		ctrl.release.push(Channel::Body);
	}
	LiveFrame::new(frame, ctrl).unwrap()
}
fn main() {
	let mut args = std::env::args().skip(1);
	let addr: SocketAddr = args.next().unwrap().parse().unwrap();
	let mut line = String::new();
	std::io::stdin().read_line(&mut line).unwrap();
	let pass = Pass::new(&Code::parse(line.trim()).expect("invalid pairing code")).unwrap();
	let lan = Lan {
		pass: Some(pass),
		..Lan::default()
	};
	let topic = "probe/pose";
	if let Some(run) = args.next() {
		let run = run.parse().unwrap();
		let sender = open_lan(&Lan {
			listen: vec![listen_at(addr, "probe")],
			..lan
		})
		.unwrap();
		for step in 1..=150 {
			sender.motion(topic, &encode_live(&sample(run, step))).unwrap();
			sleep(Duration::from_millis(35));
		}
	} else {
		let receiver = open_lan(&Lan {
			connect: vec![connect_to(addr)],
			..lan
		})
		.unwrap();
		let (tx, rx) = std::sync::mpsc::channel();
		let _hold = receiver
			.on_motion(topic, move |s| {
				let _ = tx.send(decode_live(s.payload().to_bytes().as_ref()).unwrap());
			})
			.unwrap();
		let end = Instant::now() + Duration::from_secs(28);
		for run in 1..=2 {
			let mut next = 1;
			let mut base = 0;
			while next <= 3 {
				let got = rx.recv_timeout(end.saturating_duration_since(Instant::now())).unwrap();
				let seq = got.frame().header.sequence;
				if got.frame().sender_id != sample(run, 1).frame().sender_id {
					continue;
				}
				if next == 1 && seq % 3 == 1 {
					base = seq - 1;
				}
				if seq != base + next {
					continue;
				}
				assert_eq!(got, sample(run, seq));
				println!("instance {run} step {next} sequence {seq} verified");
				next += 1;
			}
		}
	}
}
