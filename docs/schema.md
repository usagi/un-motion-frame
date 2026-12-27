# UNMotionFrame スキーマ

[ライブ入力](live.md)、[伝送](transport.md)、[移行](migration.md)と併せて使用する。

この文書は `un-motion-frame` **v2.0.0** のスキーマ規約を定義する。
以前の版との差分は本ページ末尾の「変更点」の各節を参照。

`UNMotionFrame` は、フレーム単位のモーションデータを表すトランスポート非依存の
スキーマである。送信側は JSONL、MessagePack、CBOR、UNLink、in-process channel など
任意の経路で送信できる。ただし、どの経路を使ってもフレームの意味は変わらない。

## 互換性

- `MotionHeader.magic` は常に `UNMF`。
- `version_major = 2`、`version_minor = 0`。
- 受信側は未知の object field を無視する。
- 送信側は、他の repository が使い始めた enum variant 名を安定させる。
- serde format では public API に書かれた Rust field 名と enum variant 名を使う。
  例: `timestamp_basis`、`ModelLocal`。
- 種類 (enum) を増やしてよい。受信側は知らない種類を `Unknown`（`SampleState` は `Missing`）として読む。
  値を持たない種類の enum へ、値を持つ種類は足さない。
- 新しい optional field には、古い frame を decode できるよう妥当な default を用意する。
- minor version の更新で field を追加することは許されるが、既存 field の意味を変えない。
  意味を変える破壊的変更は **major version の更新** を伴う。
- transport 層 (例: UNLink) で **schema major** をトピック名に埋めるなどして、互換性のない major
  版が同じバスに同居しても誤デコードしない構造を作ることが望ましい。`docs/transport.md`
  も参照。

## 時刻

すべての timestamp は、`timestamp_basis` が示す clock における unsigned nanoseconds。

- `capture_timestamp_ns`: camera、tracker、source が input を sample した時刻。
- `frame_timestamp_ns`: buffer と interpolation が使う論理的な presentation time。
- `processed_timestamp_ns`: 送信側がこの frame を構築し終えた時刻。
- `expected_dt_ns` (v1.1, optional): 送信側が想定している 1 frame あたりの公称インターバル
  (nanoseconds)。受信側のバッファや補間は actual な inter-arrival time を優先するが、
  この値があると latency 補正や再生レート推定の初期値として使える。値が無い場合は受信側
  が arrival 間隔から推定するか、固定値を仮定してよい。

同期が確認された同一時計内でのみ presentation、capture の順で時刻を参照する。
未同期・時刻不明なら受信単調時計で並べ、同一ストリーム内の重複・逆順を sequence で排除する。
異なる送信者の生タイムスタンプを直接比較しない。再生位置と sequence は別である。

## ストリーム識別

ライブでは主体、送信者、論理ストリーム、計測元を区別する。
識別、採用範囲、順序、複数入力の切替は [ライブ入力の規則](live.md) に従う。
ファイルの読込みにライブ送信者は不要。再送時に新たに割り当てる。

## 座標

`MotionHeader` の `coordinate_space`、`handedness`、`length_unit` は、その frame 内の
全 transform の数値基準を表す。将来の extension が明示しない限り、個別 sample ごと
には変わらない。

UNMotionFrame の送信側に推奨する canonical space は次の通り。

- `coordinate_space = UNMotion`
- `handedness = LeftHanded`
- `length_unit = Meter`
- +X は subject の右
- +Y は上
- +Z は subject の前方

Unity や VMC と同じ左手系である。1.1 までのこの文書は `RightHanded` と書いていたが、誤りだった。
向きの説明と、実際に流れていた体の骨の値は変わらない。版1 の送り手の `handedness` は当てにせず、
`coordinate_space = UNMotion` なら上の向きとして読む。

体・目・手首・指のすべてが、この同じ軸を使う (v2)。基準は腕を真横へ伸ばした姿勢 (T ポーズ)。回転の見本:

|動き|`rotation` (x, y, z, w)|
|---|---|
|頭や目を本人の右へ 30 度|(0, 0.259, 0, 0.966)|
|頭や目を上へ 30 度|(-0.259, 0, 0, 0.966)|
|左腕を下ろす、左手の指を曲げる (90 度)|(0, 0, 0.707, 0.707)|
|右腕を下ろす、右手の指を曲げる (90 度)|(0, 0, -0.707, 0.707)|

版1 の `UNMotion` では、指の回転だけ x と y の符号が逆だった。`decode_frame_v1` と `encode_frame_v1` が
直すので、これらを使うアプリは版2 の軸だけを考えればよい。

他の space も許可するが、送信側は実際の座標系に合わせて header を設定する。

- `Camera`: camera-relative metric、または source-native camera space。
- `NormalizedImage`: normalized image coordinates。通常は 0.0 から 1.0。
- `ModelLocal`: target model または parent に相対な local transform space。
- `ModelWorld`: model scene 内の world transform space。
- `Vmc`: VMC/VMCP-compatible coordinates。

quaternion は `(x, y, z, w)` で、normalized であることが望ましい。受信側は zero
ではない quaternion を適用前に renormalize できる。

## Transform の意味

`TransformSample` は partial transform data を運ぶ。`None` は「この component が
sample に存在しない」という意味で、zero ではない。

- `translation`: `length_unit` に基づく position。
- `rotation`: frame coordinate basis に基づく orientation quaternion。
- `scale`: component scale。missing scale は identity scale と扱う。
- `linear_velocity`: translation delta per second。
- `angular_velocity`: radians per second の angular velocity vector。

`HumanoidPose` では次の規約を使う。

- `root` は subject の model/root transform。`translation` は、送信側が決めた基準の姿勢からのずれ。
- 位置を送る時の `length_unit` は、実寸 (`Meter` など) か、両肩の間を 1 とする `ShoulderWidth` にする。
  受信側は必ず単位を見る。`Normalized` と `Unknown` の位置は使わない。
- `BoneSample.transform` は、送信側が metadata や extension で別途明示しない限り
  humanoid bone の parent-local transform。
- local bone rotation は、retargeter が target avatar の rest pose を基準に適用する。
- world-space source data は、可能な限り publish 前に parent-local bone transform へ
  変換する。

この規約は UN Avatar にとって重要である。renderer は bone ごとに world か parent-local
かを推測せず、humanoid bone を VRM/glTF skeleton へ retarget できる。

## Humanoid Bones

`HumanoidBone` は一般的な VRM humanoid set に従う。

- torso: `Hips`, `Spine`, `Chest`, `UpperChest`, `Neck`, `Head`
- arms: `LeftShoulder`, `LeftUpperArm`, `LeftLowerArm`, `LeftHand`,
  `RightShoulder`, `RightUpperArm`, `RightLowerArm`, `RightHand`
- legs: `LeftUpperLeg`, `LeftLowerLeg`, `LeftFoot`, `LeftToes`,
  `RightUpperLeg`, `RightLowerLeg`, `RightFoot`, `RightToes`
- face attachments: `LeftEye`, `RightEye`, `Jaw`

enum discriminant は stable identifier である。並べ替えない。bone がさらに必要な場合は、
新しい variant を末尾に追加する。

UN Avatar はこれらの bone を `SkeletonProfile` / `RetargetMap` 経由で map する。
missing bone は許可される。fallback、twist-bone distribution、rest-pose correction、
scale correction は受信側の責務。

## Hands

`HandMotion.wrist` はその hand の wrist/root transform。前腕を親とし、
体と同じ軸で書く (v2)。`LeftHand` / `RightHand` の骨もあれば、受信側は骨の方を使う。`FingerPose` は 1 本の finger
と ordered joint transform を持つ。

finger joint order:

- `Thumb`: metacarpal, proximal, distal, tip
- `Index`, `Middle`, `Ring`, `Little`: metacarpal, proximal, intermediate,
  distal, tip

tracker が全 joint を提供できない場合は、分かる prefix だけを入れ、confidence/state
を適切に設定する。受信側は vector length を固定と仮定せず、必ず確認する。

## Face, Eyes, Expressions

`FaceMotion.head` は、提供される場合の face/head transform。humanoid `Head` bone data
と `FaceMotion.head` は同時に存在し得る。受信側は skeleton retargeting には
humanoid bone を優先し、face-specific stabilization や diagnostics には
`FaceMotion.head` を使う。

`EyeMotion` は left、right、combined gaze を運ぶ。2.0 の direction は頭部に対する眼球の相対方向で、
軸の向きは canonical space と同じ。有限の単位ベクトルを送る。首を右に振って眼球が
頭に対して正面なら (0,0,1)。世界方向を得るときだけ頭の回転を一度合成する。
世界方向しかない入力は同時刻の頭の逆回転で変換し、基準が不明なら運転に採用しない。

視線の決まり (2.0):

- 左右は、いつも subject 本人から見た左右。鏡の表示は受信側で扱う。
- 目の向きを動かす物は1つだけ使う。目ごとに `eyes` → 目の骨 (`LeftEye` / `RightEye`) → `eyeLook` の表情の順で、
  先に見つかった使える物を採る。型付き視線では同側の目、次に combined を使う。
  水平角は atan2(x,z)、仰角は atan2(y,hypot(x,z))。右・上が正。真上・真下では水平角は不定。
- 点数から作った目安の角度は、`parts.eyes.state` を `Inferred` にする。
- `eyes` に入れるのは向きだけ。`-1.0..=1.0` の点数や、度の値を入れない。
- 目が見えない時は視線を送らず、`parts.eyes.absence` に理由を書く。正面を向いた値で埋めない。
- `eyes` の角度は、人の目の角度。アバターの目の骨を回す角度ではない。30 度をそのまま骨へ入れると、
  瞳が隠れるモデルがある。受信側は、モデルの視線の範囲 (VRM の `lookAt` など) に合わせて縮める。
- 版1 には、正面を -Z で書く送信側があった。`decode_frame_v1` は、`UNMotion` の空間では前後を必ず正面にそろえる。
- 向きは上の canonical space で書く。見本の値:

  |見ている先|`direction` (x, y, z)|
  |---|---|
  |正面|(0, 0, 1)|
  |本人の右 30 度|(0.5, 0, 0.866)|
  |上 30 度|(0, 0.5, 0.866)|

expression name は UTF-8 identifier。推奨 namespace は次の通り。

- `vrm0:<BlendShapeClipName>`
- `vrm1:<ExpressionName>`
- `vmc:<BlendShapeName>`
- `un:<semantic-name>`

**正式な名前は、ARKit の 52 個 (`ARKIT_EXPRESSIONS`)。接頭辞を付けず、`jawOpen` のように書く** (v2)。
送信側は、対応する動きがあればこの名前にそろえる。ほかの名前には上の接頭辞を付ける。
受信側は、互換のため `arkit:` 付きや大文字始まり (`JawOpen`) も読む。`value` は通常 `0.0..=1.0`。namespace が別 range を
文書化していない限り、受信側は範囲外 value を clamp できる。

UN Avatar では expression sample は expression layer への input である。priority、
additive/override/multiply blending、preset、conflict resolution は avatar 側 layer
の責務。

### 重複と既定

- 同一 frame 内で **同じ name の expression sample を複数 entry にしない**。送信側は
  最終 value を 1 件だけ載せる。値の合成は送信側で済ませる。
- 受信側は、互換のため複数 entry を受け取ったときは **後勝ち** で 1 件に丸める。
- `ExpressionSample.state` が無い (v1.0 sender 由来) frame をデコードしたときの **既定値は
  `Valid`** (v1.1)。v1.0 では `Missing` だったが、「entry が存在する」こと自体が
  「value が利用可能」を意味するため。state を「保留」「フェード」させたい sender は
  明示的に `Held` / `Decayed` を入れる。
- 2.0 では表情を含む更新はそのストリームの表情一式を置換する。省いた名前はそのストリームの寄与から外す。
  頭だけの face や空の表情配列は表情への操作なし。最後の表情を消す時は明示的な解除を使う。
  別ストリームの表情や口は消さない。

## MotionSignal の互換規約

**使わない予定** (v2)。新しい送信側は使わない。版2 の間は、既存の受信側のために読めるまま残す。

`MotionSignal` は、typed field にまだ載せていない tracker-specific data や
compatibility data を運ぶ escape hatch である。新しい送信側は可能な限り `body`、
`face`、`eyes`、`left_hand`、`right_hand` を使い、既存の受信側との互換が必要な
場合に signal も併用する。

UNMotion / VMC 互換で使う既定 signal 名は次の通り。

- head: `head.yaw`, `head.pitch`, `head.roll`
- eye: `eye.left.yaw`, `eye.right.yaw`, `eye.left.pitch`, `eye.right.pitch`
- face ARKit/Perfect Sync: `face.<ARKitBlendShapeName>`
- arm point: `arm.<left|right>.<shoulder|elbow|wrist>.<x|y|z>`
- hand palm basis: `hand.<left|right>.palm.<forward|across|normal>.<x|y|z>`
- hand wrist scalar: `hand.<left|right>.wrist.<x|y|z|pitch|yaw|roll>`
- finger curl: `hand.<left|right>.<thumb|index|middle|ring|little>.curl`
- finger joint curl:
  `hand.<left|right>.<thumb|index|middle|ring|little>.<mcp|pip|dip>.curl`
- finger spread: `hand.<left|right>.<thumb|index|middle|ring|little>.spread`
- presence flag: `hand.<left|right>.present`

これらの scalar value は原則 `-1.0..=1.0` または `0.0..=1.0` の normalized 値。
ただし point や basis vector の component は header の coordinate basis に従う。
受信側は unknown signal を無視し、known signal でも `state != Valid` や
non-finite value を低信頼として扱う。

## Confidence と State

confidence value は `0.0..=1.0`。

- `1.0`: direct high-confidence source data。
- `0.0`: useful confidence なし。

confidence は **測れた確かさ** で、値の大きさではない。正面を見ている、口を閉じている、のように
値が 0 に近い時も、測れていれば下げない。

送信側は NaN と infinity を避ける。ライブでは非有限の値を測定ゼロに置き換えず、該当サンプルを無効とする。

`TrackingState` は body/face/eye/hand/source 全体を表す。`SampleState` は個別 sample
を表す。

- `Valid`: measured かつ usable。
- `Inferred`: 他の data から derived。
- `Held`: 前 frame から repeat。
- `Decayed`: held だが reliability が低下中。
- `Fallback` (v2): 測った物が無く、休みの姿勢で埋めた。状態は state だけで伝え、`notes` は人が読むためだけに使う。
- `Missing`: unavailable。

受信側の扱いの目安 (v2):

|状態|測った物と数えるか|表示に使うか|
|---|---|---|
|`Valid` / `Inferred`|数える|使う|
|`Held` / `Decayed` / `Fallback`|数えない|使ってよい|
|`Missing`|数えない|該当サンプルの実測を無効化。別部位には触れない|

マウスのように、休みの姿勢で動くと困る出力では `Fallback` を使わない。

## Sources

`sources` は indexed list。`source_index` field はこの vector を参照する。index は
frame ごと。範囲外参照は禁止。並べ替え・結合時に再採番し、一覧を削る場合は参照も外す。送信側は可能なら stream 全体で source order を安定させるが、受信側
は identity 判定にそれへ依存しない。identity には `source_id` を使う。

## Metadata と Extensions

`MotionMetadata` は人間向けの notes、生成元情報、schema identity、小さな extension
value を運ぶ。extension entry は次を使う。

- `namespace`: reverse-DNS または短い project namespace。例:
  `network.usagi.unmotion`。
- `name`: その namespace 内の key。
- `value`: UTF-8 payload。structured data が必要なら JSON text を使う。

大きな binary blob、tracker-specific landmark、calibration file は frame 外で運び、
extension metadata から参照する。

## Transport の指針

この crate は transport を定義しない。推奨 envelope は次の通り。

- JSONL: 1 行に serialized `UNMotionFrame` 1 個。
- MessagePack/CBOR: message ごとに frame 1 個。
- UNLink: motion stream ごとに topic を分け、value は serialized frame。
  公式の UNLink wire 規約は同 workspace の `un-motion-frame-zenoh` crate と
  `docs/transport.md` を参照。

transport envelope は routing、topic、QoS、arrival timestamp metadata を追加できる。
ただし frame semantics は変えない。

## Keyframe ヒント (forward-compat)

v1.1 では keyframe / delta frame の区別を明示する field は導入していない。
v1.0 sender / v1.1 sender ともに「すべての frame は full frame」として扱う。

将来 minor version で `MotionExtension` の予約 namespace
`network.usagi.unmotion.keyframe` を経由した keyframe ヒントを追加する可能性がある。
受信側は、未知の extension は無視する規約 (上記「互換性」節) に従い、現状ではこの
slot を意識する必要は無い。

## v1.0 → v1.1 変更点

- `MotionHeader.version_minor` を `0` から `1` に更新。
- `MotionHeader.stream_id: Option<String>` を追加 (optional, default `None`)。
- `MotionHeader.expected_dt_ns: Option<u64>` を追加 (optional, default `None`)。
- `ExpressionSample.state` の **欠落時の既定値** を `Missing` から `Valid` に変更。
  既存 sender が `state` を毎フレーム明示している場合は影響なし。
- `MotionMetadata.schema_version` の既定値を `"1.0.0"` から `"1.1.0"` に更新。
- transport 規約として **`un-motion-frame-zenoh` crate** を新設 (本 crate の外側で定義)。
- 既存 field の意味・型は変更していない。v1.0 sender が生成したフレームは v1.1 receiver で
  そのまま decode できる。

## draft.1 → 2.0

- ライブは版2専用。主体を明示し、送信者と更新元を識別。未指定を本人と見なす規則は旧資産の読込みに限る。
- 明示解除と欠測を分離。入力の切替期限と古い値の利用期限を分離。口だけ、頭だけの更新を許す。
- 旧資産は形式別に読んだ後、一度だけ正規化する。未変換の値を新版として書き出さない。

## v1.1 → v2.0 変更点（draft.1 時点の履歴、上記改訂が優先）

- `subject`: 誰の体か。無ければ本人 (`Owner`)。`Unknown` は、どの体も動かさない。
  `Owner` は送り手から見た本人なので、受信側は `sender_id` / `stream_id` と組で割り当てる。
- `mouth`: 声から作った口。あ・い・う・え・お と閉じの合計は 1 以下。
  - カメラの口は今までどおり `face.expressions` に置く。同じ口を両方に載せない。
  - 黙っている間もミュート中も、値 0 で送り続ける。`Muted` は、送り手がミュートを知っている時だけ使う。
  - 同じ `subject` に同じ `origin` の口が2つ来たら、先に居た方を使い、1秒途切れたら替わる。
  - 口だけを体より細かい間隔で送る時は、体と別の `stream_id` にする。
- `sent_age_ns` / `mouth.age_ns`: 測ってから送るまでの時間。分からなければ `None`。
- `parts`: 部位ごとの経過時間 `age_ns`、状態 `state` (骨のような1つずつの状態を持てない部位のため)、見えない理由 `absence` (`Occluded` / `OutOfView` / `Disabled` / `Unknown`)。
  部位が無い時も書ける。`age_ns` が無い部位は `sent_age_ns` を使う。
- `SampleState::Fallback` と `LengthUnit::ShoulderWidth` を追加。版1 へは `Held` と `Normalized` として渡す。
- 表情の正式な名前と、位置の単位を決めた。`MotionSignal` は使わない予定。
- `sender_id`: 送り手ごとに重ならない値。`stream_id` は別の PC と重なりうる。
- 口・目・表情だけのフレームを、体の動きが来たと数えない (`UNMotionFrame::moves_body`)。
- 知らない種類の受け皿として、`HumanoidBone` / `Finger` / `MotionSignalValue` に `Unknown` を追加。
  受信時に `UNMotionFrame::tidy` が取り除くので、`decode_frame` の結果には現れない。
