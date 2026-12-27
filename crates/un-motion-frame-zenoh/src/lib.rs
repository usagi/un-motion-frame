//! UNMotionFrame compatibility codec and UNLink publisher/subscriber.
//!
//! Historical Rust API names and Cargo features remain valid for products
//! loading existing profiles. The runtime transport is UNLink, with local IPC
//! and paired QUIC. Legacy v1 payloads do not imply Zenoh network compatibility.
//! Use InMemoryBackend or ReplayBackend for tests without a live session.
//!
//! # Live input (2.0)
//!
//! ```
//! use un_motion_frame::{CoordinateSpace, UNMotionFrame, live::{Controls, LiveFrame}};
//! use un_motion_frame_zenoh::{InMemoryBackend, Publisher, Subscriber, ZenohTopicStrategy};
//! let mut bus = InMemoryBackend::new();
//! let sub = Subscriber::declare_live(&mut bus, ZenohTopicStrategy::default()).unwrap();
//! let mut publisher = Publisher::new(bus);
//! let mut frame = UNMotionFrame::new(1);
//! frame.sender_id = Some("example-instance".into()); // Use a unique ID per running sender.
//! frame.header.coordinate_space = CoordinateSpace::UNMotion;
//! let input = LiveFrame::new(frame, Controls::default()).unwrap();
//! publisher.send_live(&input).unwrap();
//! let message = sub.try_recv_message().unwrap();
//! assert_eq!(sub.decode_live(&message).unwrap(), input);
//! ```
//!
//! Live protobuf uses `unmf/live/v2/<mode>/<base>[/<segment>]`. Validate the route and
//! apply the receiver's channel policy after decoding. The earlier `send` and
//! `declare` APIs remain for migration and do not carry live control semantics.

//! `docs/zenoh-transport.md` も参照。

#![forbid(unsafe_code)]

pub mod asset;
mod codec;
mod error;
mod in_memory;
#[cfg(feature = "zenoh-transport")]
pub mod lan;
#[cfg(feature = "zenoh-transport")]
pub mod local;
mod publisher;
mod replay;
mod subscriber;
mod topic;
mod transport;
mod v1;
mod wire;

pub use codec::{decode_frame, encode_frame};
pub use error::Error;
pub use in_memory::{InMemoryBackend, PublishedMessage};
pub use publisher::{Publisher, PublisherBackend};
pub use replay::ReplayBackend;
pub use subscriber::{FrameReader, ReceivedMessage, Subscriber, SubscriberBackend, SubscriptionHandle};
pub use topic::{TopicMode, ZenohTopicStrategy, sanitize_segment};
pub use transport::ZenohSessionConfig;
pub use v1::{MIC_EXPRESSIONS, SPEECH_EXPRESSIONS, decode_frame_v1, encode_frame_v1};
pub use wire::{decode_live, encode_live};

#[cfg(feature = "zenoh-transport")]
pub use publisher::ZenohSessionBackend;
#[cfg(feature = "zenoh-transport")]
pub use subscriber::ZenohSubscriberBackend;

/// この crate が想定する UNMotionFrame の schema major version。
///
/// `ZenohTopicStrategy::default()` の `schema_major` と一致する。
pub const SCHEMA_MAJOR: u16 = 2;

/// Historical TCP port for reading old profiles. UNLink does not open a TCP listener.
pub const DEFAULT_UNMFZ_TCP_PORT: u16 = 47_447;
