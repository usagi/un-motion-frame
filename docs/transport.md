# UNMF 2.0 の伝送規約

[スキーマ](schema.md)と[ライブ入力の規則](live.md)を適用する。実装の参照先は [Protobuf](../crates/un-motion-frame-zenoh/proto/un_motion_frame_v2.proto)、[変換](../crates/un-motion-frame-zenoh/src/wire.rs)、[経路](../crates/un-motion-frame-zenoh/src/topic.rs)。

## フレームと接続

- ライブの送信単位は encode_live が生成する Protobuf の1フレーム。decode_live で検証する。主体と送信インスタンスを必須とし、空の制御情報にも live の存在が必要。未知の相手を既定のアバターへ自動割当しない。
- UNLink 1.0.1 のローカル通信は同一ユーザーの Windows 名前付きパイプまたは Linux の Unix domain socket を使う。リモートはペアリングコードを使う QUIC。探索で得た候補だけで認可しない。旧 TCP アドレスから平文接続を自動生成しない。
- 型付き経路は [un-motion-frame-link](../crates/un-motion-frame-link/src/lib.rs) の Output と Inbox を使う。経路ごとに接続を分け、通常の差分と解除を順序通り扱う。音声専用の最新値と混ぜない。接続消失時にはその接続の寄与を回収し、別経路の入力を維持する。
- 互換セッションは [un-link-session](../crates/un-link-session/src/runtime.rs) を使う。既存のトピックと複数購読者を扱う。型付き経路と互換セッションは異なる伝送形式であり、送受両端で同じ方式を選ぶ。

## 互換セッションの形式

UNLink のトピックは `unmf/2/session`。状態は JSON の配列 [セッションID, 購読パターン配列]。ID は符号なし128ビットの整数。LAN では購読一覧を送らない。両経路に同じセッションが現れた場合はローカルを優先する。

イベントはレコードの連結。各レコードは後続長 u32、種別 u8、照合用ID u64、キーのUTF-8バイト長 u16、キー、残りが本文。整数はビッグエンディアン。キーは1〜1024バイト。長さ欄を含むイベント全体で最大1 MiB。種別1はデータ、2は問い合わせ、3は応答。ネットワークからの入力はデータのモーション購読だけに渡す。ローカル操作やプレビューの問い合わせには渡さない。

ライブキーは `unmf/live/v2/{mode}/{base}`。mode は frame、source、stream。後二者では末尾に送信元またはストリームのセグメントを足す。互換データ用の `{base}/v2` や明示した版1用の `{base}/v1` と分離する。旧版のMessagePackをライブ入力として解釈しない。

## 互換性

歴史的なパッケージ名 un-motion-frame-zenoh と機能名 zenoh-transport は既存ソース用に維持。Zenoh のルーターや外部パッチは不要。旧Zenohアプリとの直接通信は対象外。旧設定・収録は[移行規則](migration.md)で扱い、VMCPの変換は外部アダプターで行う。
