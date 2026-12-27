#![cfg(all(feature = "local-pipe", target_os = "linux"))]
//! 探す試験。外へ向けた受信口を開くので、Windows ではファイアウォールの窓が出る。隔離した Linux で動かす。

use std::time::Duration;
use un_motion_frame_zenoh::lan::{Code, Pass, find, listen_at};
use un_motion_frame_zenoh::local::{Lan, open_lan};

#[test]
fn a_waiting_pc_is_found_by_name_and_nobody_joins_by_itself() {
	let pass = Pass::new(&Code::generate().unwrap()).unwrap();
	let wait = |name: &str, port: u16| {
		open_lan(&Lan {
			pass: Some(pass.clone()),
			listen: vec![listen_at(([0, 0, 0, 0], port).into(), name)],
			announce: true,
			..Lan::default()
		})
		.unwrap()
	};
	let (a, b) = (wait("ゲーム用 PC", 47447), wait("配信用 PC", 47448));
	let old = open_lan(&Lan {
		listen: vec!["tcp/0.0.0.0:47447".into()],
		announce: true,
		..Lan::default()
	});
	assert!(old.is_err());
	let found = find(Duration::from_secs(3)).unwrap();
	eprintln!("{found:?}");
	let names: Vec<_> = found.iter().map(|f| f.name.as_deref()).collect();
	assert_eq!(names, [Some("ゲーム用 PC"), Some("配信用 PC")]);
	assert!(found[0].addresses.iter().all(|a| a.port() == 47447) && !found[0].addresses.is_empty());
	assert!(found[1].addresses.iter().all(|a| a.port() == 47448));
	for session in [&a, &b] {
		assert_eq!(session.peers().len(), 0);
	}
}
