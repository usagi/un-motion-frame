//! F1. A receiver belongs to one target. Routes are local permissions, never read from a packet.
use super::*;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Channel {
	Unknown,
	Body,
	Head,
	Expressions,
	Eyes,
	LeftHand,
	RightHand,
	Voice,
	Speech,
}
use Channel::*;
pub const CHANNELS: [Channel; 8] = [Body, Head, Expressions, Eyes, LeftHand, RightHand, Voice, Speech];
pub const HOLD_NS: u64 = 1_000_000_000;

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Controls {
	pub release: Vec<Channel>,
	pub lost: Vec<Channel>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct LiveFrame {
	frame: UNMotionFrame,
	controls: Controls,
	muted_corrected: bool,
}
fn id(s: &str) -> bool {
	!s.trim().is_empty() && !s.chars().any(char::is_control)
}
pub fn valid_subject(s: &Subject) -> bool {
	s.kind != SubjectKind::Unknown && s.id.as_deref().map_or(s.kind == SubjectKind::Owner, id)
}
pub fn valid_weights(m: &MouthMotion) -> bool {
	let values = m.vowels.iter().chain([&m.closed]);
	values.clone().all(|v| (0.0..=1.0).contains(v)) && values.sum::<f32>() <= 1.0 + f32::EPSILON
}

impl LiveFrame {
	pub fn new(mut frame: UNMotionFrame, mut controls: Controls) -> Result<Self, &'static str> {
		let h = &frame.header;
		if h.magic != MotionHeader::MAGIC || h.version_major != 2 {
			return Err("expected UNMF 2");
		}
		if !frame.metadata.schema_version.is_empty() && !frame.metadata.schema_version.starts_with("2.") {
			return Err("inconsistent schema version");
		}
		if !valid_subject(&frame.subject) {
			return Err("invalid subject");
		}
		if !frame.sender_id.as_deref().is_some_and(id) || !h.stream_id.as_deref().is_none_or(id) {
			return Err("invalid sender or stream");
		}
		if frame.sources.iter().any(|s| !id(&s.source_id)) {
			return Err("invalid source");
		}
		let n = frame.sources.len();
		visit_indices(&mut frame, |index| {
			if index.is_some_and(|i| usize::from(i) >= n) {
				Err("dangling source index")
			} else {
				Ok(())
			}
		})?;
		let mut muted_corrected = false;
		if let Some(m) = &mut frame.mouth
			&& matches!(m.state, MouthState::Muted | MouthState::Silent)
		{
			muted_corrected = m.closed != 0. || m.vowels != [0.; 5];
			m.closed = 0.;
			m.vowels = [0.; 5];
		}
		for list in [&mut controls.release, &mut controls.lost] {
			let mut seen = Vec::new();
			list.retain(|c| {
				if *c == Unknown || seen.contains(c) {
					false
				} else {
					seen.push(*c);
					true
				}
			});
		}
		Ok(Self {
			frame,
			controls,
			muted_corrected,
		})
	}
	pub fn frame(&self) -> &UNMotionFrame {
		&self.frame
	}
	pub fn controls(&self) -> &Controls {
		&self.controls
	}
	pub fn corrected_silence(&self) -> bool {
		self.muted_corrected
	}
}

/// Only measured or inferred values appear here. An empty selection is distinct from zero.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
	Root(TransformSample),
	Bone(BoneSample),
	Head(TransformSample),
	Expression(ExpressionSample),
	LeftGaze(GazeSample),
	RightGaze(GazeSample),
	CombinedGaze(GazeSample),
	BlinkLeft(f32),
	BlinkRight(f32),
	Wrist(TransformSample),
	Finger(FingerPose),
	Mouth(MouthMotion),
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Item {
	Root,
	Bone(HumanoidBone),
	Head,
	Expression(String),
	LeftGaze,
	RightGaze,
	CombinedGaze,
	BlinkLeft,
	BlinkRight,
	Wrist,
	Finger(Finger),
	Mouth,
}
#[derive(Debug)]
pub struct Observation {
	pub value: Value,
	pub inferred: bool,
	pub source: Option<MotionSourceInfo>,
}
#[derive(Default)]
struct Update {
	values: HashMap<Item, Observation>,
	missing: Vec<Item>,
	lost: bool,
	present: bool,
	age: u64,
}
fn usable(t: TrackingState) -> bool {
	matches!(t, TrackingState::Valid | TrackingState::Partial | TrackingState::Recovering)
}
fn quality(v: f32) -> bool {
	v > 0. && v <= 1.
}
fn finite(v: &Vec3f) -> bool {
	v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}
fn transform(t: &TransformSample) -> bool {
	let vectors = [&t.translation, &t.scale, &t.linear_velocity, &t.angular_velocity];
	(t.rotation.is_some() || vectors.iter().any(|v| v.is_some()))
		&& vectors.into_iter().flatten().all(finite)
		&& t.rotation.as_ref().is_none_or(|q| {
			let norm = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
			norm.is_finite() && norm > 0.
		})
}
fn observe(f: &UNMotionFrame, c: Channel) -> Update {
	let mut u = Update::default();
	if matches!(c, Voice | Speech) {
		if let Some(m) = &f.mouth
			&& matches!((m.origin, c), (MouthOrigin::Voice, Voice) | (MouthOrigin::Speech, Speech))
		{
			u.present = true;
			u.age = m.age_ns.or(f.sent_age_ns).unwrap_or(0);
			if m.state != MouthState::Unknown && valid_weights(m) {
				u.values.insert(
					Item::Mouth,
					Observation {
						value: Value::Mouth(m.clone()),
						inferred: false,
						source: None,
					},
				);
			} else {
				u.missing.push(Item::Mouth)
			}
		}
		return u;
	}
	let (part, parent) = match c {
		Body => (f.parts.body, f.body.as_ref().map(|v| (v.tracking_state, v.confidence))),
		Head | Expressions => (f.parts.face, f.face.as_ref().map(|v| (v.tracking_state, v.confidence))),
		Eyes => (f.parts.eyes, f.eyes.as_ref().map(|v| (v.tracking_state, v.confidence))),
		LeftHand => (f.parts.left_hand, f.left_hand.as_ref().map(|v| (v.tracking_state, v.confidence))),
		RightHand => (f.parts.right_hand, f.right_hand.as_ref().map(|v| (v.tracking_state, v.confidence))),
		_ => return u,
	};
	u.age = part.age_ns.or(f.sent_age_ns).unwrap_or(0);
	u.lost = part.absence.is_some() || matches!(parent, Some((TrackingState::Lost, _)));
	if u.lost {
		return u;
	}
	let Some((tracking, confidence)) = parent else { return u };
	let mut add = |key: Item, value: Value, ok: bool, state: SampleState, index: Option<u16>| {
		u.present = true;
		let source = index.and_then(|i| f.sources.get(usize::from(i)));
		let parent_state = part.state.unwrap_or(SampleState::Valid);
		if !usable(tracking)
			|| [state, parent_state]
				.iter()
				.any(|v| matches!(v, SampleState::Held | SampleState::Decayed | SampleState::Fallback))
		{
			return;
		}
		if !ok
			|| !quality(confidence)
			|| [state, parent_state].contains(&SampleState::Missing)
			|| index.is_some() && !source.is_some_and(|s| usable(s.state) && quality(s.confidence))
		{
			u.values.remove(&key);
			u.missing.push(key);
			return;
		}
		u.values.insert(
			key,
			Observation {
				value,
				inferred: [state, parent_state].contains(&SampleState::Inferred),
				source: source.cloned(),
			},
		);
	};
	let valid = SampleState::Valid;
	match c {
		Body => {
			if let Some(p) = f.body.as_ref().and_then(|b| b.humanoid.as_ref()) {
				if let Some(t) = &p.root {
					add(Item::Root, Value::Root(t.clone()), transform(t), valid, None)
				}
				for b in &p.bones {
					if b.bone != HumanoidBone::Unknown {
						add(
							Item::Bone(b.bone),
							Value::Bone(b.clone()),
							quality(b.confidence) && transform(&b.transform),
							b.state,
							b.source_index,
						)
					}
				}
			}
		}
		Head => {
			if let Some(t) = f.face.as_ref().and_then(|b| b.head.as_ref()) {
				add(Item::Head, Value::Head(t.clone()), transform(t), valid, None)
			}
		}
		Expressions => {
			for e in &f.face.as_ref().unwrap().expressions {
				add(
					Item::Expression(e.name.clone()),
					Value::Expression(e.clone()),
					quality(e.confidence) && e.value.is_finite() && id(&e.name),
					e.state,
					e.source_index,
				)
			}
		}
		Eyes => {
			let e = f.eyes.as_ref().unwrap();
			for (key, g, make) in [
				(Item::LeftGaze, &e.left_gaze, Value::LeftGaze as fn(GazeSample) -> Value),
				(Item::RightGaze, &e.right_gaze, Value::RightGaze),
				(Item::CombinedGaze, &e.combined_gaze, Value::CombinedGaze),
			] {
				if let Some(g) = g {
					let v = &g.direction;
					let norm = v.x * v.x + v.y * v.y + v.z * v.z;
					add(
						key,
						make(g.clone()),
						quality(g.confidence)
							&& (norm - 1.).abs() < 0.002
							&& g.origin.as_ref().is_none_or(finite)
							&& g.target.as_ref().is_none_or(finite),
						valid,
						g.source_index,
					)
				}
			}
			if let Some(b) = e.blink_left {
				add(Item::BlinkLeft, Value::BlinkLeft(b), (0.0..=1.0).contains(&b), valid, None)
			}
			if let Some(b) = e.blink_right {
				add(Item::BlinkRight, Value::BlinkRight(b), (0.0..=1.0).contains(&b), valid, None)
			}
		}
		LeftHand | RightHand => {
			let h = if c == LeftHand { &f.left_hand } else { &f.right_hand }.as_ref().unwrap();
			if let Some(t) = &h.wrist {
				add(Item::Wrist, Value::Wrist(t.clone()), transform(t), valid, None)
			}
			for p in &h.fingers {
				if p.finger != Finger::Unknown {
					add(
						Item::Finger(p.finger),
						Value::Finger(p.clone()),
						quality(p.confidence) && !p.joints.is_empty() && p.joints.iter().all(transform),
						valid,
						None,
					)
				}
			}
		}
		_ => {}
	}
	u
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Origin {
	pub route: String,
	pub subject: Subject,
	pub sender: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Series {
	pub origin: Origin,
	pub stream: Option<String>,
}
#[derive(Debug)]
struct Contribution {
	series: Series,
	expires: u64,
	fresh: u64,
	values: HashMap<Item, Observation>,
}
#[derive(Default, Debug)]
struct Slot(Vec<Contribution>);
impl Slot {
	fn tick(&mut self, t: u64) {
		self.0.retain_mut(|v| {
			if t >= v.fresh {
				v.values.clear()
			}
			t < v.expires
		})
	}
}
#[derive(Debug, Default)]
pub struct Report {
	/// Compare with the series of an effective item before treating it as newly measured.
	pub accepted_series: Option<Series>,
	pub accepted: Vec<Channel>,
	pub released: Vec<Channel>,
	pub lost: Vec<Channel>,
	pub conflict: Vec<Channel>,
	pub late: Vec<Channel>,
	pub blocked: Vec<Channel>,
	pub invalid: Vec<Channel>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
	Unbound,
	Duplicate,
	Capacity,
	Clock,
	Retired,
}
/// Build one per target and connection generation. Pin by permitting just one route for a channel.
pub struct Receiver {
	routes: HashMap<(String, Subject), Vec<Channel>>,
	high: HashMap<Series, u64>,
	retired: std::collections::HashSet<Origin>,
	slots: HashMap<Channel, Slot>,
	limits: HashMap<Channel, u64>,
	now: u64,
	capacity: usize,
}
impl Receiver {
	pub fn new(capacity: usize) -> Self {
		Self {
			routes: HashMap::new(),
			high: HashMap::new(),
			retired: Default::default(),
			slots: HashMap::new(),
			limits: HashMap::new(),
			now: 0,
			capacity,
		}
	}
	/// Configure before the first packet. Rebinding requires flushing the old queue and replacing the receiver.
	pub fn allow(&mut self, route: &str, subject: Subject, channels: &[Channel]) -> Result<(), &'static str> {
		if !self.high.is_empty() || !id(route) || !valid_subject(&subject) || channels.contains(&Unknown) {
			return Err("invalid or active binding");
		}
		self.routes.insert((route.into(), subject), channels.to_vec());
		Ok(())
	}
	pub fn set_limit_ns(&mut self, c: Channel, ns: u64) -> Result<(), &'static str> {
		if !self.high.is_empty() || c == Unknown || !(1..=HOLD_NS).contains(&ns) {
			return Err("invalid or active deadline");
		}
		self.limits.insert(c, ns);
		Ok(())
	}
	pub fn limit_ns(&self, c: Channel, period: Option<u64>) -> u64 {
		self.limits.get(&c).copied().unwrap_or_else(|| {
			period
				.filter(|v| *v != 0)
				.map_or(100_000_000, |v| v.saturating_mul(3).clamp(60_000_000, 250_000_000))
		})
	}
	/// Advance even without packets. All timestamps use the receiver's monotonic clock, in ns.
	pub fn advance(&mut self, t: u64) -> Result<(), Reject> {
		if t < self.now {
			return Err(Reject::Clock);
		}
		self.now = t;
		for slot in self.slots.values_mut() {
			slot.tick(t)
		}
		Ok(())
	}
	/// Only after the host invalidates all queued work for this route's old generation.
	/// Retain bindings, the monotonic clock and contributions from other connections.
	pub fn reset_route(&mut self, route: &str) {
		self.high.retain(|s, _| s.origin.route != route);
		self.retired.retain(|o| o.route != route);
		for slot in self.slots.values_mut() {
			slot.0.retain(|v| v.series.origin.route != route);
		}
	}
	pub fn retire(&mut self, origin: &Origin) {
		if self.high.keys().any(|k| k.origin == *origin) {
			self.retired.insert(origin.clone());
			for slot in self.slots.values_mut() {
				slot.0.retain(|v| v.series.origin != *origin)
			}
		}
	}
	pub fn selected(&self, c: Channel) -> Option<&Origin> {
		Some(&self.slots.get(&c)?.0.first()?.series.origin)
	}
	/// Enumerate the effective values for retargeting. More recent series shadow older contributions per item.
	pub fn items(&self, c: Channel) -> impl Iterator<Item = (&Item, &Series, &Observation)> {
		let all = self.slots.get(&c).map_or(&[][..], |s| s.0.as_slice());
		all.iter().enumerate().flat_map(move |(i, v)| {
			v.values
				.iter()
				.filter_map(move |(k, obs)| (!all[i + 1..].iter().any(|later| later.values.contains_key(k))).then_some((k, &v.series, obs)))
		})
	}
	pub fn get(&self, c: Channel, key: &Item) -> Option<(&Series, &Observation)> {
		self.slots
			.get(&c)?
			.0
			.iter()
			.rev()
			.find_map(|v| Some((&v.series, v.values.get(key)?)))
	}
	pub fn receive(&mut self, t: u64, route: &str, live: &LiveFrame) -> Result<Report, Reject> {
		self.advance(t)?;
		let f = live.frame();
		let binding = (route.to_owned(), f.subject.clone());
		let allowed = self.routes.get(&binding).ok_or(Reject::Unbound)?;
		let origin = Origin {
			route: binding.0,
			subject: binding.1,
			sender: f.sender_id.clone().unwrap(),
		};
		if self.retired.contains(&origin) {
			return Err(Reject::Retired);
		}
		let series = Series {
			origin,
			stream: f.header.stream_id.clone(),
		};
		if let Some(n) = self.high.get_mut(&series) {
			if *n >= f.header.sequence {
				return Err(Reject::Duplicate);
			}
			*n = f.header.sequence;
		} else {
			if self.high.len() >= self.capacity {
				return Err(Reject::Capacity);
			}
			self.high.insert(series.clone(), f.header.sequence);
		}
		let mut r = Report::default();
		for c in CHANNELS {
			let u = observe(f, c);
			let release = live.controls.release.contains(&c);
			let lost = live.controls.lost.contains(&c) || u.lost;
			if !release && !lost && !u.present {
				continue;
			}
			if !allowed.contains(&c) {
				r.blocked.push(c);
				continue;
			}
			if (release && lost) || ((release || lost) && u.present) {
				r.conflict.push(c);
				continue;
			}
			let ttl = self.limit_ns(c, f.header.expected_dt_ns);
			let slot = &mut self.slots.entry(c).or_default().0;
			if slot.first().is_some_and(|v| v.series.origin != series.origin) {
				r.blocked.push(c);
				continue;
			}
			let pos = slot.iter().position(|v| v.series == series);
			if release {
				if let Some(i) = pos {
					slot.remove(i);
					r.released.push(c)
				}
			} else if lost {
				if let Some(i) = pos {
					slot[i].values.clear();
					r.lost.push(c)
				}
			} else if u.age >= ttl {
				r.late.push(c);
			} else {
				if !u.missing.is_empty() {
					r.invalid.push(c);
					if let Some(i) = pos {
						for key in &u.missing {
							slot[i].values.remove(key);
						}
					}
				}
				if !u.values.is_empty() {
					if let Some(i) = pos {
						slot.remove(i);
					}
					slot.push(Contribution {
						series: series.clone(),
						values: u.values,
						expires: t.saturating_add(HOLD_NS - u.age),
						fresh: t.saturating_add(ttl - u.age),
					});
					r.accepted.push(c);
				}
			}
		}
		if !r.accepted.is_empty() {
			r.accepted_series = Some(series);
		}
		Ok(r)
	}
}

pub fn visit_indices<E>(f: &mut UNMotionFrame, mut visit: impl FnMut(&mut Option<u16>) -> Result<(), E>) -> Result<(), E> {
	if let Some(p) = f.body.as_mut().and_then(|b| b.humanoid.as_mut()) {
		for b in &mut p.bones {
			visit(&mut b.source_index)?
		}
	}
	if let Some(face) = &mut f.face {
		for e in &mut face.expressions {
			visit(&mut e.source_index)?
		}
	}
	if let Some(e) = &mut f.eyes {
		for g in [&mut e.left_gaze, &mut e.right_gaze, &mut e.combined_gaze].into_iter().flatten() {
			visit(&mut g.source_index)?
		}
	}
	for s in &mut f.signals {
		visit(&mut s.source_index)?
	}
	Ok(())
}
