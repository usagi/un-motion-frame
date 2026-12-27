//! 待っているだけの時の負荷を見る。`cargo run --release --features local-pipe --example local_idle`
#[cfg(all(windows, feature = "local-pipe"))]
fn main() {
	use un_motion_frame_zenoh::local::{Place, Role, open_in};
	let _session = open_in(
		&Place::new(format!("un-link-idle-{}", std::process::id()), 16).unwrap(),
		&[],
		Role::Receiver,
		None,
	)
	.unwrap();
	std::thread::sleep(std::time::Duration::from_secs(30));
}
#[cfg(not(all(windows, feature = "local-pipe")))]
fn main() {
	eprintln!("needs Windows and the local-pipe feature");
}
