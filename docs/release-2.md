# UNMotionFrame 2.0.0

## 日本語

- 誰の動きかを表す主体と、起動ごとの送信元を分離。複数アバターやAI共演者を独立して扱える。
- 頭部、視線、表情、手、音声などを個別に解除できる。途絶や再接続の際に別入力を維持し、解除後に遅れて届いた古い値を拒否する。
- 同一PCではWindows名前付きパイプまたはLinuxのUnixドメインソケット、ネットワークでは合言葉を使ったQUICに対応。

**移行時の注意**　送受信の両端を更新する。旧Zenoh版とは直接通信できない。旧TCP設定は再ペアリングが必要。旧設定と収録の原本を残し、移行後の一式を検査してから切り替える。

## English

- Separate subjects from sender instances so multiple avatars and AI companions can share a session.
- Release channels independently, retain unrelated inputs during disconnects, and reject stale updates after release.
- Use same-user Windows named pipes or Linux Unix domain sockets locally and paired QUIC over the network.

**Breaking change** — Upgrade both peers. Legacy Zenoh applications cannot connect directly. Pair old TCP routes again. Keep original settings and recordings until the migrated set has been verified.

[Schema](https://github.com/usagi/un-motion-frame/blob/2.0.0/docs/schema.md) · [Migration](https://github.com/usagi/un-motion-frame/blob/2.0.0/docs/migration.md) · [Transport](https://github.com/usagi/un-motion-frame/blob/2.0.0/docs/transport.md)
