use super::*;
use generation::*;
use std::{fs, path::PathBuf};
fn bytes(s: &str) -> Vec<u8> {
	s.as_bytes().to_owned()
}
const CONNECT: &str = r#"[un_avatar.links.actor]
capabilities=["ai_control"]
[un_avatar.links.actor.unmfz]
base_key_expr="studio/guest"
schema_major=1 # preserve
[other]
schema_major=1
"#;
const AVATAR: &str = r#"[motion.unmotion_zenoh]
key="legacy"
subscriptions=[{id="studio/me",port=40000},{id="studio/guest",port=50000}]
"#;
fn doc(data: &[u8]) -> DocumentMut {
	std::str::from_utf8(data).unwrap().parse().unwrap()
}
#[test]
fn four_apps_and_rename() {
	let m = "[runtimeSelection]\r\nzenohV1Enabled = true # old\r\nzenohPlainTcpPort = 15000\r\nzenohLanEnabled = false\r\n";
	let v = "[input]\nunmf_z_key='studio/me'\nvmc_osc_port=39539\n[driving]\ngain=134\n";
	let rows = vec![
		(Kind::Avatar, bytes(AVATAR)),
		(Kind::Connect, bytes(CONNECT)),
		(Kind::Motion, bytes(m)),
		(Kind::Tracker, bytes(v)),
	];
	let out = plan(&rows).unwrap();
	assert_eq!(out[3], bytes(v));
	assert_eq!(out[2], bytes(&m.replace("true", "false")));
	let c = doc(&out[1]);
	assert_eq!(c["other"]["schema_major"].as_integer(), Some(1));
	let link = &c["un_avatar"]["links"]["actor"]["unmfz"];
	assert_eq!(link["schema_major"].as_integer(), Some(2));
	assert!(c.to_string().contains("2 # preserve"));
	let id = link["subject_id"].as_str().unwrap();
	let a = doc(&out[0]);
	let list = a["motion"]["unmotion_zenoh"]["subscriptions"].as_array().unwrap();
	assert_eq!(list.len(), 2);
	assert!(list.get(0).unwrap().as_inline_table().unwrap().get("subject_id").is_none());
	assert_eq!(
		list.get(1).unwrap().as_inline_table().unwrap().get("subject_id").unwrap().as_str(),
		Some(id)
	);
	let renamed = out[..2]
		.iter()
		.enumerate()
		.map(|(i, data)| {
			(
				rows[i].0,
				bytes(&std::str::from_utf8(data).unwrap().replace("studio/guest", "other/new")),
			)
		})
		.collect::<Vec<_>>();
	let updated = plan(&renamed).unwrap();
	assert!(std::str::from_utf8(&updated[0]).unwrap().contains(id));
}
#[test]
fn ambiguous_links() {
	let input = (Kind::Connect, bytes(CONNECT));
	for row in [
		(Kind::Tracker, bytes("[input]\nunmf_z_key='studio/guest'")),
		(Kind::Avatar, bytes(&AVATAR.replace("port=50000", "lan_enabled=true"))),
		(Kind::Avatar, bytes(&AVATAR.replace("port=50000", "subject_id='other'"))),
		(Kind::Connect, bytes(CONNECT)),
	] {
		assert!(plan(&[input.clone(), row]).is_err())
	}
}
const GRAPH: &str = r#"[[nodes]]
id="version"
feature="flowgraph.literal.int"
properties.value=1
[[nodes]]
id="publish"
feature="flowgraph.unmfz.publish"
[[edges]]
from="version:value"
to="publish:schema_major"
"#;
#[test]
fn literal_scope() {
	let check = |g: &str| plan(&[(Kind::Graph, bytes(g))]);
	assert_eq!(check(GRAPH).unwrap()[0], bytes(&GRAPH.replace("value=1", "value=2")));
	let shared = format!("{GRAPH}[[edges]]\nfrom='version:value'\nto='other:fps'\n");
	assert!(check(&shared).is_err());
	assert!(check(&GRAPH.replace("literal.int", "arithmetic.add")).is_err());
	let other = GRAPH.replace("flowgraph.unmfz.publish", "another.product");
	assert_eq!(check(&other).unwrap()[0], bytes(&other))
}
#[test]
fn interrupted_and_restored() {
	let owner = tempfile::Builder::new().prefix("unmf-offline-").tempdir().unwrap();
	let root = owner.path().to_owned();
	fs::write(root.join("PURPOSE"), "UNMF synthetic migration test").unwrap();
	let group = [
		(Kind::Connect, PathBuf::from("link.toml")),
		(Kind::Avatar, PathBuf::from("profile.toml")),
	];
	fs::write(root.join("link.toml"), CONNECT).unwrap();
	fs::write(root.join("profile.toml"), AVATAR).unwrap();
	fs::create_dir(root.join(".unmf-staging-orphan")).unwrap();
	fs::write(root.join(".unmf-staging-orphan/link.toml"), "truncated").unwrap();
	assert_eq!(selected(&root, &group).unwrap(), root);
	let routes = root.join("routes.json");
	assert!(export_routes(&root, &group, &routes).is_err());
	assert!(!routes.exists());
	let active = prepare(&root, &group).unwrap();
	export_routes(&root, &group, &routes).unwrap();
	let route_bytes = fs::read(&routes).unwrap();
	let data: serde_json::Value = serde_json::from_slice(&route_bytes).unwrap();
	assert!(data["studio/guest"]["subject_id"].is_string());
	assert!(export_routes(&root, &group, &routes).is_err());
	assert_eq!(fs::read(&routes).unwrap(), route_bytes);
	assert_ne!(active, root);
	assert_eq!(active, prepare(&root, &group).unwrap());
	let target = active.join("link.toml");
	let backup = fs::read(&target).unwrap();
	fs::write(&target, "modified").unwrap();
	assert!(selected(&root, &group).is_err());
	assert!(rollback(&root, &group).is_err());
	fs::write(&target, backup).unwrap();
	let saved = rollback(&root, &group).unwrap().unwrap();
	assert!(saved.is_dir());
	assert_eq!(selected(&root, &group).unwrap(), root);
	assert_eq!(fs::read(root.join("profile.toml")).unwrap(), bytes(AVATAR));
	assert_eq!(fs::read(root.join("link.toml")).unwrap(), bytes(CONNECT));
	assert!(prepare(&root, &[(Kind::Avatar, PathBuf::from("../escape"))]).is_err());
	owner.close().unwrap();
}

#[test]
#[ignore = "needs the Connect examples"]
fn repository_examples() {
	let dir = std::env::var_os("UNMF_TEST_CONNECT_REPO").unwrap();
	let root = PathBuf::from(dir);
	let mut samples = vec![(Kind::Connect, fs::read(root.join("conf.example-avatar-ai-control.toml")).unwrap())];
	let input = root.join("flowgraph.example");
	for entry in fs::read_dir(&input).unwrap() {
		let file = entry.unwrap().path().join("main.flowgraph.toml");
		if !file.is_file() {
			continue;
		}
		let data = fs::read_to_string(&file).unwrap();
		if !data.contains("schema_major") {
			continue;
		}
		println!("{}", file.parent().unwrap().file_name().unwrap().to_string_lossy());
		samples.push((Kind::Graph, bytes(&data)));
	}
	let count = samples.len() - 1;
	assert!(count >= 9);
	for file in [
		"assets/avatar-poses/compact-greeting/greeting-hand.unmf.json",
		"assets/avatar-poses/compact-greeting/neutral.unmf.json",
		"flowgraph.example/avatar-pose-asset/pose.unmf.json",
		"flowgraph.example/avatar-pose-asset/neutral.unmf.json",
	] {
		samples.push((Kind::Pose, fs::read(root.join(file)).unwrap()));
	}
	let new = plan(&samples).unwrap();
	assert_eq!(new.len(), count + 5);
	for pose in &new[count + 1..] {
		assert_eq!(asset::json(pose).unwrap().frame.header.version_major, 2)
	}
	println!("{count} graphs and 4 poses reloaded");
}

#[test]
fn unchanged_config_is_byte_exact() {
	let original = bytes("[input]\r\nunmf_z_key='studio/me'");
	assert_eq!(plan(&[(Kind::Tracker, original.clone())]).unwrap(), [original]);
	assert!(plan(&[(Kind::Motion, bytes("profiles=1"))]).is_err());
}

#[test]
fn ambiguous_config_does_not_assign_a_guest() {
	for invalid in ["studio/ /guest", " studio/guest", "studio/*"] {
		assert!(plan(&[(Kind::Connect, bytes(&CONNECT.replace("studio/guest", invalid)))]).is_err());
	}
	for invalid in ["connect=1", "lan_enabled='true'"] {
		let settings = AVATAR.replace("port=50000", invalid);
		assert!(plan(&[(Kind::Connect, bytes(CONNECT)), (Kind::Avatar, bytes(&settings))]).is_err());
	}
}

#[test]
fn scalar_avatar_becomes_bound_subscription_and_default_is_local() {
	let group = [
		(Kind::Motion, bytes("[runtimeSelection]\nzenohEnabled=true")),
		(
			Kind::Connect,
			bytes(
				"[un_avatar.links.actor]\ncapabilities=['ai_control']\n[un_avatar.links.actor.unmfz]\nbase_key_expr='guest'\nschema_major=1",
			),
		),
		(Kind::Avatar, bytes("[motion.unmotion_zenoh]\nkey='guest'")),
	];
	assert!(local_routes(&group).is_err());
	let migrated = plan(&group).unwrap();
	let doc = std::str::from_utf8(&migrated[2]).unwrap().parse::<DocumentMut>().unwrap();
	let rx = &doc["motion"]["unmotion_zenoh"];
	assert_eq!(rx["key"].as_str(), Some("guest"));
	let id = rx["subscriptions"][0]["subject_id"].as_str().unwrap();
	let next = group
		.iter()
		.zip(migrated.iter())
		.map(|((kind, _), data)| (*kind, data.clone()))
		.collect::<Vec<_>>();
	let map: serde_json::Value = serde_json::from_slice(&local_routes(&next).unwrap()).unwrap();
	assert_eq!(map["guest"]["subject_id"], id);
	assert!(map["un-motion/frame"]["endpoint"].is_string());
}
