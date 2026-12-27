//! UNMotion、UN Avatar、関連ツールで共有するトランスポート非依存の
//! モーションフレームスキーマ。
//!
//! データモデルは意図的にトランスポート中立にしている。JSON、JSONL、
//! MessagePack、CBOR、Zenoh、UDP adapter、in-process buffer のいずれでも
//! フレームの意味は同じである。wire と retargeting の規約は `docs/schema.md`。

#![forbid(unsafe_code)]

pub mod live;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct Vec2f {
	pub x: f32,
	pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct Vec3f {
	pub x: f32,
	pub y: f32,
	pub z: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct Quatf {
	pub x: f32,
	pub y: f32,
	pub z: f32,
	pub w: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum TimestampBasis {
	UnixEpoch,
	Monotonic,
	SourceLocal,
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum CoordinateSpace {
	Camera,
	NormalizedImage,
	ModelLocal,
	ModelWorld,
	Vmc,
	UNMotion,
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum Handedness {
	LeftHanded,
	RightHanded,
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum LengthUnit {
	Meter,
	Centimeter,
	Millimeter,
	/// 送り手しか尺度を知らない値。受け手は位置に使わない。
	Normalized,
	/// 両肩の間を 1 とする (v2)。版1 へは `Normalized` として渡す。
	ShoulderWidth,
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum TrackingState {
	Valid,
	Partial,
	Lost,
	Recovering,
	Stale,
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum SampleState {
	Valid,
	Inferred,
	Held,
	Decayed,
	/// 測った物が無く、休みの姿勢で埋めた (v2)。版1 へは `Held` として渡す。
	Fallback,
	/// 知らない状態も、使える値とみなさない。
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Missing,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct MotionHeader {
	pub magic: [u8; 4],
	pub version_major: u16,
	pub version_minor: u16,
	pub sequence: u64,
	pub timestamp_basis: TimestampBasis,
	pub capture_timestamp_ns: u64,
	pub frame_timestamp_ns: u64,
	pub processed_timestamp_ns: u64,
	pub coordinate_space: CoordinateSpace,
	pub handedness: Handedness,
	pub length_unit: LengthUnit,
	/// 同一プロデューサが複数の独立ストリームを並走させる場合に、
	/// それらを区別する論理的な識別子 (free-form UTF-8)。
	///
	/// 例: 1 台のマシンで「右側カメラ Mediapipe」と「左側カメラ Mediapipe」を別ストリームとして
	/// publish するとき、両者の `producer` が同じでも `stream_id` で受信側が区別できる。
	///
	/// v1.0 frame には存在しないため、デコード時は `None` が既定値。
	#[cfg_attr(feature = "serde", serde(default))]
	pub stream_id: Option<String>,
	/// プロデューサが意図する 1 frame あたりの公称インターバル (nanoseconds)。
	///
	/// 受信側のバッファや補間は actual な inter-arrival time を優先するが、
	/// この値があるとレイテンシ補正や再生レート推定の初期値として使える。
	///
	/// v1.0 frame には存在しないため、デコード時は `None` が既定値。
	#[cfg_attr(feature = "serde", serde(default))]
	pub expected_dt_ns: Option<u64>,
}

impl MotionHeader {
	pub const MAGIC: [u8; 4] = *b"UNMF";
	pub const VERSION_MAJOR: u16 = 2;
	pub const VERSION_MINOR: u16 = 0;

	pub fn new(sequence: u64) -> Self {
		Self {
			magic: Self::MAGIC,
			version_major: Self::VERSION_MAJOR,
			version_minor: Self::VERSION_MINOR,
			sequence,
			timestamp_basis: TimestampBasis::Unknown,
			capture_timestamp_ns: 0,
			frame_timestamp_ns: 0,
			processed_timestamp_ns: 0,
			coordinate_space: CoordinateSpace::Unknown,
			handedness: Handedness::Unknown,
			length_unit: LengthUnit::Unknown,
			stream_id: None,
			expected_dt_ns: None,
		}
	}
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum MotionSourceKind {
	WebcamPose,
	ImagePose,
	VideoPose,
	VmcInput,
	FaceId,
	Manual,
	Dummy,
	Replay,
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct MotionSourceInfo {
	pub source_id: String,
	pub source_kind: MotionSourceKind,
	pub display_name: Option<String>,
	pub confidence: f32,
	pub latency_ns: Option<u64>,
	pub state: TrackingState,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct TransformSample {
	pub translation: Option<Vec3f>,
	pub rotation: Option<Quatf>,
	pub scale: Option<Vec3f>,
	pub linear_velocity: Option<Vec3f>,
	pub angular_velocity: Option<Vec3f>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u16)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum HumanoidBone {
	Hips = 0,
	Spine = 1,
	Chest = 2,
	UpperChest = 3,
	Neck = 4,
	Head = 5,
	LeftShoulder = 6,
	LeftUpperArm = 7,
	LeftLowerArm = 8,
	LeftHand = 9,
	RightShoulder = 10,
	RightUpperArm = 11,
	RightLowerArm = 12,
	RightHand = 13,
	LeftUpperLeg = 14,
	LeftLowerLeg = 15,
	LeftFoot = 16,
	LeftToes = 17,
	RightUpperLeg = 18,
	RightLowerLeg = 19,
	RightFoot = 20,
	RightToes = 21,
	LeftEye = 22,
	RightEye = 23,
	Jaw = 24,
	/// 新しい版の送り手が使う、この版の知らない骨。`UNMotionFrame::tidy` が取り除く。
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown = u16::MAX,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct BoneSample {
	pub bone: HumanoidBone,
	pub transform: TransformSample,
	pub confidence: f32,
	pub source_index: Option<u16>,
	pub state: SampleState,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct HumanoidPose {
	pub root: Option<TransformSample>,
	pub bones: Vec<BoneSample>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct BodyMotion {
	pub tracking_state: TrackingState,
	pub confidence: f32,
	pub humanoid: Option<HumanoidPose>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct ExpressionSample {
	pub name: String,
	pub value: f32,
	pub confidence: f32,
	pub source_index: Option<u16>,
	/// state を持たない v1.0 sender からのフレームには `Valid` を既定値として補う。
	///
	/// 元々の `SampleState::default()` は `Missing` だが、ExpressionSample が **存在する** こと自体が
	/// 「value が利用可能」を意味するため、欠落時の解釈としては `Missing` よりも `Valid` の方が
	/// 受信側ロジックを単純化できる。state を「保留」「フェード」させたい sender は明示的に
	/// `Held` / `Decayed` を入れる。
	#[cfg_attr(feature = "serde", serde(default = "expression_sample_default_state"))]
	pub state: SampleState,
}

#[cfg(feature = "serde")]
fn expression_sample_default_state() -> SampleState {
	SampleState::Valid
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct FaceMotion {
	pub tracking_state: TrackingState,
	pub confidence: f32,
	pub head: Option<TransformSample>,
	pub expressions: Vec<ExpressionSample>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct GazeSample {
	pub origin: Option<Vec3f>,
	pub direction: Vec3f,
	pub target: Option<Vec3f>,
	pub confidence: f32,
	pub source_index: Option<u16>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct EyeMotion {
	pub tracking_state: TrackingState,
	pub confidence: f32,
	pub left_gaze: Option<GazeSample>,
	pub right_gaze: Option<GazeSample>,
	pub combined_gaze: Option<GazeSample>,
	pub blink_left: Option<f32>,
	pub blink_right: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum Finger {
	Thumb,
	Index,
	Middle,
	Ring,
	Little,
	/// この版の知らない指。`UNMotionFrame::tidy` が取り除く。
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct FingerPose {
	pub finger: Finger,
	pub joints: Vec<TransformSample>,
	pub confidence: f32,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct HandMotion {
	pub tracking_state: TrackingState,
	pub confidence: f32,
	pub wrist: Option<TransformSample>,
	pub fingers: Vec<FingerPose>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum MotionSignalValue {
	Bool(bool),
	Scalar(f32),
	Vec2(Vec2f),
	Vec3(Vec3f),
	Quat(Quatf),
	/// この版の知らない型。`UNMotionFrame::tidy` が取り除く。
	Unknown,
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for MotionSignalValue {
	fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
		struct Visitor;
		impl<'de> serde::de::Visitor<'de> for Visitor {
			type Value = MotionSignalValue;
			fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
				f.write_str("a motion signal value")
			}
			fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
				Ok(MotionSignalValue::Unknown)
			}
			fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
				let kind: String = map
					.next_key()?
					.ok_or_else(|| serde::de::Error::custom("empty motion signal value"))?;
				Ok(match kind.as_str() {
					"Bool" => MotionSignalValue::Bool(map.next_value()?),
					"Scalar" => MotionSignalValue::Scalar(map.next_value()?),
					"Vec2" => MotionSignalValue::Vec2(map.next_value()?),
					"Vec3" => MotionSignalValue::Vec3(map.next_value()?),
					"Quat" => MotionSignalValue::Quat(map.next_value()?),
					_ => {
						map.next_value::<serde::de::IgnoredAny>()?;
						MotionSignalValue::Unknown
					}
				})
			}
		}
		deserializer.deserialize_any(Visitor)
	}
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct MotionSignal {
	pub name: String,
	pub value: MotionSignalValue,
	pub confidence: f32,
	pub source_index: Option<u16>,
	pub state: SampleState,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct MotionExtension {
	pub namespace: String,
	pub name: String,
	pub value: String,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct MotionMetadata {
	pub schema_name: String,
	pub schema_version: String,
	pub producer: Option<String>,
	pub notes: Vec<String>,
	pub extensions: Vec<MotionExtension>,
}

impl Default for MotionMetadata {
	fn default() -> Self {
		Self {
			schema_name: "UNMotionFrame".to_string(),
			schema_version: "2.0.0".to_string(),
			producer: None,
			notes: Vec::new(),
			extensions: Vec::new(),
		}
	}
}

/// 表情の正式な名前。ARKit の 52 個で、接頭辞を付けない。
///
/// ほかの名前には `vrm1:` や `vmc:` などの接頭辞を付ける。
pub const ARKIT_EXPRESSIONS: [&str; 52] = [
	"browDownLeft",
	"browDownRight",
	"browInnerUp",
	"browOuterUpLeft",
	"browOuterUpRight",
	"cheekPuff",
	"cheekSquintLeft",
	"cheekSquintRight",
	"eyeBlinkLeft",
	"eyeBlinkRight",
	"eyeLookDownLeft",
	"eyeLookDownRight",
	"eyeLookInLeft",
	"eyeLookInRight",
	"eyeLookOutLeft",
	"eyeLookOutRight",
	"eyeLookUpLeft",
	"eyeLookUpRight",
	"eyeSquintLeft",
	"eyeSquintRight",
	"eyeWideLeft",
	"eyeWideRight",
	"jawForward",
	"jawLeft",
	"jawOpen",
	"jawRight",
	"mouthClose",
	"mouthDimpleLeft",
	"mouthDimpleRight",
	"mouthFrownLeft",
	"mouthFrownRight",
	"mouthFunnel",
	"mouthLeft",
	"mouthLowerDownLeft",
	"mouthLowerDownRight",
	"mouthPressLeft",
	"mouthPressRight",
	"mouthPucker",
	"mouthRight",
	"mouthRollLower",
	"mouthRollUpper",
	"mouthShrugLower",
	"mouthShrugUpper",
	"mouthSmileLeft",
	"mouthSmileRight",
	"mouthStretchLeft",
	"mouthStretchRight",
	"mouthUpperUpLeft",
	"mouthUpperUpRight",
	"noseSneerLeft",
	"noseSneerRight",
	"tongueOut",
];

/// 見えない理由。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum Absence {
	/// 机や体で隠れている。
	Occluded,
	/// 画面の外にある。
	OutOfView,
	/// 使わない設定になっている。
	Disabled,
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct PartInfo {
	/// この部位を測ってから送るまで。`None` ならフレームの `sent_age_ns` を使う。
	pub age_ns: Option<u64>,
	/// 部位が無いか、見失っている時の理由。
	pub absence: Option<Absence>,
	/// 骨や表情のような1つずつの状態を持てない部位 (`eyes` や手) の状態。`None` なら `Valid` とみなす。
	///
	/// 点数から作った目安の視線は `Inferred`。
	pub state: Option<SampleState>,
}

/// 部位ごとの添え書き。部位そのものが無い時も書ける。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Parts {
	pub body: PartInfo,
	pub face: PartInfo,
	pub eyes: PartInfo,
	pub left_hand: PartInfo,
	pub right_hand: PartInfo,
}

/// 誰の体か。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum SubjectKind {
	/// 送り手から見た本人。別の PC の送り手と並ぶと、本人は2人になる。
	#[default]
	Owner,
	/// 配信の相棒など、本人と別に話すキャラクター。
	Companion,
	/// `Subject::id` で見分ける、ほかの誰か。
	Other,
	/// この版の知らない種類。どの体も動かさない。
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

/// 項目が無いフレームは本人とみなす。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct Subject {
	pub kind: SubjectKind,
	/// 表示名ではなく、変わらない識別子。`Other` には必ず入れる。
	#[cfg_attr(feature = "serde", serde(default))]
	pub id: Option<String>,
}

/// 口の動きを何から作ったか。
///
/// カメラの口は `FaceMotion::expressions` に置く。母音へ直すと、顎やすぼめの情報が減るため。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum MouthOrigin {
	/// マイクの声。
	Voice,
	/// 読み上げなど、作った声。
	Speech,
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum MouthState {
	Active,
	/// 動いているが、声が無い。
	Silent,
	/// 送り手がミュートを知っている時だけ使う。
	Muted,
	#[default]
	#[cfg_attr(feature = "serde", serde(other))]
	Unknown,
}

/// 口。黙っている間もミュート中も、値 0 で送り続ける。送られて来ない事は「止まっている」を表す。
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct MouthMotion {
	pub origin: MouthOrigin,
	pub state: MouthState,
	/// あ・い・う・え・お。0〜1 で、`closed` との合計は 1 以下。
	pub vowels: [f32; 5],
	/// 「ん」「ま」などの閉じ。
	pub closed: f32,
	/// 声を取ってから送るまでの時間。体の `sent_age_ns` とは別。
	#[cfg_attr(feature = "serde", serde(default))]
	pub age_ns: Option<u64>,
}

impl MouthMotion {
	/// 数でない値を 0 に、範囲を 0〜1 に、合計を 1 以下にする。
	pub fn tidy(&mut self) {
		let values = || {
			self.vowels
				.iter()
				.chain([&self.closed])
				.map(|v| if v.is_finite() { v.clamp(0., 1.) } else { 0. })
		};
		let scale = 1. / values().sum::<f32>().max(1.);
		let mut tidied = values().map(|v| v * scale).collect::<Vec<_>>().into_iter();
		for value in self.vowels.iter_mut().chain([&mut self.closed]) {
			*value = tidied.next().unwrap_or(0.);
		}
	}
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct UNMotionFrame {
	pub header: MotionHeader,
	#[cfg_attr(feature = "serde", serde(default))]
	pub sources: Vec<MotionSourceInfo>,
	#[cfg_attr(feature = "serde", serde(default))]
	pub body: Option<BodyMotion>,
	#[cfg_attr(feature = "serde", serde(default))]
	pub face: Option<FaceMotion>,
	#[cfg_attr(feature = "serde", serde(default))]
	pub eyes: Option<EyeMotion>,
	#[cfg_attr(feature = "serde", serde(default))]
	pub left_hand: Option<HandMotion>,
	#[cfg_attr(feature = "serde", serde(default))]
	pub right_hand: Option<HandMotion>,
	#[cfg_attr(feature = "serde", serde(default))]
	pub signals: Vec<MotionSignal>,
	#[cfg_attr(feature = "serde", serde(default))]
	pub metadata: MotionMetadata,
	/// 誰の体か (v2)。
	#[cfg_attr(feature = "serde", serde(default))]
	pub subject: Subject,
	/// 声から作った口 (v2)。
	#[cfg_attr(feature = "serde", serde(default))]
	pub mouth: Option<MouthMotion>,
	/// 測ってから送るまでの時間 (v2)。測った時刻が分からない入力では `None`。
	#[cfg_attr(feature = "serde", serde(default))]
	pub sent_age_ns: Option<u64>,
	/// 部位ごとの経過時間と、見えない理由 (v2)。
	#[cfg_attr(feature = "serde", serde(default))]
	pub parts: Parts,
	/// 送り手ごとに重ならない識別子 (v2)。起動ごとに変わってよい。
	#[cfg_attr(feature = "serde", serde(default))]
	pub sender_id: Option<String>,
}

impl UNMotionFrame {
	pub fn new(sequence: u64) -> Self {
		Self {
			header: MotionHeader::new(sequence),
			sources: Vec::new(),
			body: None,
			face: None,
			eyes: None,
			left_hand: None,
			right_hand: None,
			signals: Vec::new(),
			metadata: MotionMetadata::default(),
			subject: Subject::default(),
			mouth: None,
			sent_age_ns: None,
			parts: Parts::default(),
			sender_id: None,
		}
	}

	/// 体・頭・手のどれかがあるか。口や目だけのフレームを、体の動きが来たと数えない。
	pub fn moves_body(&self) -> bool {
		self.body.as_ref().is_some_and(|b| b.humanoid.is_some())
			|| self.face.as_ref().is_some_and(|f| f.head.is_some())
			|| self.left_hand.is_some()
			|| self.right_hand.is_some()
	}

	/// この版の知らない骨・指・信号を除き、口の値を決まりの範囲へ収める。受け取った直後に呼ぶ。
	pub fn tidy(&mut self) {
		if let Some(pose) = self.body.as_mut().and_then(|b| b.humanoid.as_mut()) {
			pose.bones.retain(|b| b.bone != HumanoidBone::Unknown);
		}
		for hand in [&mut self.left_hand, &mut self.right_hand].into_iter().flatten() {
			hand.fingers.retain(|f| f.finger != Finger::Unknown);
		}
		self.signals.retain(|s| s.value != MotionSignalValue::Unknown);
		if let Some(mouth) = &mut self.mouth {
			mouth.tidy();
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn header_magic_is_unmf() {
		let header = MotionHeader::new(42);
		assert_eq!(header.magic, *b"UNMF");
	}

	#[test]
	fn motion_header_new_uses_v2_0() {
		let header = MotionHeader::new(42);
		assert_eq!((header.version_major, header.version_minor), (2, 0));
		assert_eq!(header.stream_id, None);
		assert_eq!(header.expected_dt_ns, None);
	}

	#[cfg(feature = "serde")]
	#[test]
	fn frame_roundtrip_json() {
		let mut frame = UNMotionFrame::new(7);
		frame.header.stream_id = Some("rt0".to_string());
		frame.header.expected_dt_ns = Some(16_666_667);
		frame.sources.push(MotionSourceInfo {
			source_id: "dummy".to_string(),
			source_kind: MotionSourceKind::Dummy,
			display_name: Some("Dummy Engine".to_string()),
			confidence: 1.0,
			latency_ns: Some(1_000_000),
			state: TrackingState::Valid,
		});
		frame.signals.push(MotionSignal {
			name: "head.yaw".to_string(),
			value: MotionSignalValue::Scalar(0.25),
			confidence: 0.95,
			source_index: Some(0),
			state: SampleState::Valid,
		});

		let json = serde_json::to_string(&frame).expect("serialize frame");
		let decoded: UNMotionFrame = serde_json::from_str(&json).expect("deserialize frame");

		assert_eq!(decoded.header.sequence, 7);
		assert_eq!(decoded.header.stream_id.as_deref(), Some("rt0"));
		assert_eq!(decoded.header.expected_dt_ns, Some(16_666_667));
		assert_eq!(decoded.sources.len(), 1);
		assert_eq!(decoded.signals.len(), 1);
		assert_eq!(decoded.metadata.schema_name, "UNMotionFrame");
		assert_eq!(decoded.metadata.schema_version, "2.0.0");
		assert_eq!(decoded, frame);
	}

	#[cfg(feature = "serde")]
	#[test]
	fn motion_header_decodes_v1_0_json_without_stream_id_or_expected_dt_ns() {
		// v1.0 で生成された JSON には stream_id / expected_dt_ns が存在しない。
		let json = r#"{
			"magic": [85, 78, 77, 70],
			"version_major": 1,
			"version_minor": 0,
			"sequence": 17,
			"timestamp_basis": "Unknown",
			"capture_timestamp_ns": 0,
			"frame_timestamp_ns": 0,
			"processed_timestamp_ns": 0,
			"coordinate_space": "Unknown",
			"handedness": "Unknown",
			"length_unit": "Unknown"
		}"#;

		let decoded: MotionHeader = serde_json::from_str(json).expect("deserialize v1.0 header");

		assert_eq!(decoded.version_major, 1);
		assert_eq!(decoded.version_minor, 0);
		assert_eq!(decoded.sequence, 17);
		assert_eq!(decoded.stream_id, None);
		assert_eq!(decoded.expected_dt_ns, None);
	}

	#[cfg(feature = "serde")]
	#[test]
	fn expression_sample_defaults_state_to_valid_for_older_json() {
		// v1.0 では `state` 欠落が当然存在し得る。v1.1 では `Valid` を既定とする。
		let json = r#"{
			"name": "vmc:Joy",
			"value": 0.5,
			"confidence": 1.0,
			"source_index": null
		}"#;

		let decoded: ExpressionSample = serde_json::from_str(json).expect("deserialize expression sample");

		assert_eq!(decoded.name, "vmc:Joy");
		assert_eq!(decoded.state, SampleState::Valid);
	}

	#[cfg(feature = "serde")]
	#[test]
	fn metadata_defaults_for_older_json() {
		let decoded: MotionMetadata = serde_json::from_str(r#"{"notes":["legacy"]}"#).expect("deserialize metadata");

		assert_eq!(decoded.schema_name, "UNMotionFrame");
		assert_eq!(decoded.schema_version, "2.0.0");
		assert_eq!(decoded.notes, vec!["legacy"]);
		assert!(decoded.extensions.is_empty());
	}
	#[test]
	fn a_mouth_is_brought_into_range() {
		let mut mouth = MouthMotion {
			vowels: [f32::NAN, 1.5, 0.5, -1., 0.],
			closed: 0.5,
			..Default::default()
		};
		mouth.tidy();
		assert_eq!((mouth.vowels, mouth.closed), ([0., 0.5, 0.25, 0., 0.], 0.25));
		let within = MouthMotion {
			vowels: [0.3, 0.2, 0., 0., 0.],
			closed: 0.1,
			..Default::default()
		};
		let mut same = within.clone();
		same.tidy();
		assert_eq!(same, within);
	}

	#[test]
	fn only_body_head_and_hands_move_the_body() {
		let mut frame = UNMotionFrame::new(1);
		frame.mouth = Some(MouthMotion::default());
		frame.face = Some(FaceMotion {
			tracking_state: TrackingState::Valid,
			confidence: 1.,
			head: None,
			expressions: vec![],
		});
		assert!(!frame.moves_body());
		frame.left_hand = Some(HandMotion {
			tracking_state: TrackingState::Valid,
			confidence: 1.,
			wrist: None,
			fingers: vec![],
		});
		assert!(frame.moves_body());
	}
}
