# UNMotionFrame 2.0

A transport-independent motion schema for avatar, tracking, driving and AI applications.
UNLink 1.0.1 carries live data over same-user local IPC or paired QUIC.

アバター、トラッキング、運転視点、AI共演者で姿勢と表情を交換するための規格。
受信側は対象と送信元を区別し、一部の入力を解除しても他の入力を維持できる。

| Package | Version | Responsibility |
|---|---|---|
| un-motion-frame | 2.0.0 | Types, identity, validity and release rules |
| un-link-session | 0.1.0 | Local fan-out, discovery and paired QUIC |
| un-motion-frame-zenoh | 2.0.0 | Protobuf, legacy payloads and session API |
| un-motion-frame-link | 0.1.0 | Typed routes and reconnect handling |
| un-motion-frame-migrate | 2.0.0 | Offline settings and asset migration |

The historical crate name and feature zenoh-transport remain for source compatibility.
No Zenoh runtime is required. Legacy Zenoh peers need an upgrade. VMCP remains an external adapter.
旧版の設定や収録データを保全して移行する。従来のTCP接続は再ペアリングが必要。

## Example

```rust
use un_motion_frame::{CoordinateSpace, UNMotionFrame, live::{Controls, LiveFrame}};
let mut frame = UNMotionFrame::new(1);
frame.sender_id = Some("example-instance".into());
frame.header.coordinate_space = CoordinateSpace::UNMotion;
let live = LiveFrame::new(frame, Controls::default()).unwrap();
```

## Specification and verification

[Schema](docs/schema.md) · [Live inputs](docs/live.md) · [Transport](docs/transport.md) · [Migration](docs/migration.md) · [Protobuf](crates/un-motion-frame-zenoh/proto/un_motion_frame_v2.proto)

Run `cargo test --workspace --all-features -- --test-threads=1 --skip a_waiting_pc`.
The excluded Linux discovery test announces a temporary service and requires an isolated network.
Run `cargo package --workspace` to verify all archives before publication.

MIT · [License](LICENSE)
