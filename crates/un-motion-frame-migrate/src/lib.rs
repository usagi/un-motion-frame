//! Offline migrations. No device or live connections.
use anyhow::{Context, Result, bail, ensure};
use std::collections::{BTreeMap, HashSet};
use toml_edit::{DocumentMut, Item, TableLike, Value};
use un_motion_frame_zenoh::asset;
pub mod generation;
mod graph;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
	Motion,
	Connect,
	Avatar,
	Tracker,
	DeNoise,
	Graph,
	Pose,
	JsonLines,
	Framed,
}

#[derive(Default)]
pub struct Bindings {
	// Only explicit Connect AI endpoints, never inferred from a key name.
	routes: BTreeMap<String, String>,
	ids: HashSet<String>,
	owners: HashSet<String>,
}
fn table<'a>(d: &'a mut dyn TableLike, path: &[&str]) -> Result<Option<&'a mut dyn TableLike>> {
	let mut current = d;
	for key in path {
		let Some(v) = current.get_mut(key) else { return Ok(None) };
		current = v.as_table_like_mut().context("expected a table")?;
	}
	Ok(Some(current))
}
fn replace(slot: &mut Item, mut new: Value) -> Result<()> {
	*new.decor_mut() = slot.as_value().context("expected scalar")?.decor().clone();
	*slot = Item::Value(new);
	Ok(())
}
fn major(t: &mut dyn TableLike, k: &str) -> Result<()> {
	if let Some(slot) = t.get_mut(k) {
		match slot.as_integer() {
			Some(1) => replace(slot, Value::from(2))?,
			Some(2) => {}
			_ => bail!("unsupported or unresolved UNMF version"),
		}
	}
	Ok(())
}
fn key(s: &str) -> Result<&str> {
	use un_motion_frame_zenoh::{TopicMode, ZenohTopicStrategy};
	ensure!(s.trim() == s, "ambiguous route");
	let v = s.trim_end_matches('/');
	ZenohTopicStrategy::new(v, TopicMode::Frame).live_prefix()?;

	Ok(v)
}
fn each(t: &mut Item, mut visit: impl FnMut(&mut dyn TableLike) -> Result<()>) -> Result<()> {
	if let Some(list) = t.as_array_of_tables_mut() {
		for entry in list.iter_mut() {
			visit(entry)?
		}
	} else {
		for entry in t.as_array_mut().context("expected a list")?.iter_mut() {
			visit(entry.as_inline_table_mut().context("expected an inline table")?)?
		}
	}
	Ok(())
}
fn motion(t: &mut dyn TableLike, b: &mut Bindings) -> Result<()> {
	if let Some(r) = table(t, &["runtimeSelection"])? {
		let enabled = r
			.get("zenohEnabled")
			.map(|v| v.as_bool().context("invalid enable flag"))
			.transpose()?
			.unwrap_or(false);
		if enabled {
			let route = r
				.get("zenohKeyExpr")
				.map(|v| v.as_str().context("expected a motion key"))
				.transpose()?
				.unwrap_or_default()
				.trim()
				.trim_end_matches('/');
			let route = if route.is_empty() { "un-motion/frame" } else { route };
			ensure!(!b.routes.contains_key(route), "owner publisher conflicts with companion route");
			if r.get("zenohLanEnabled").is_none_or(|v| v.as_bool() == Some(false))
				&& r.get("zenohPlainTcpPort").is_none_or(|v| v.as_integer() == Some(0))
				&& r.get("zenohTopicMode")
					.is_none_or(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("frame")))
			{
				b.owners.insert(key(route)?.to_owned());
			}
		}
	}
	if let Some(r) = table(t, &["runtimeSelection"])?
		&& let Some(v) = r.get_mut("zenohV1Enabled")
		&& v.as_bool().context("expected a boolean")?
	{
		replace(v, Value::from(false))?
	}
	Ok(())
}
fn connect(t: &mut dyn TableLike, b: &mut Bindings) -> Result<()> {
	let Some(links) = table(t, &["un_avatar", "links"])? else {
		return Ok(());
	};
	for (name, link) in links.iter_mut() {
		let l = link.as_table_like_mut().context("bad avatar link")?;
		let mut ai = false;
		if let Some(caps) = l.get("capabilities") {
			for cap in caps.as_array().context("invalid capabilities")? {
				ai |= cap.as_str().context("invalid capability")? == "ai_control";
			}
		}

		let Some(z) = table(l, &["unmfz"])? else {
			ensure!(!ai, "missing AI endpoint");
			continue;
		};
		if let Some(route) = z.get("base_key_expr") {
			ensure!(route.as_str().is_some_and(|v| !v.trim().is_empty()), "missing avatar link route");
		}
		major(z, "schema_major")?;
		if !ai {
			continue;
		}
		let route = key(z.get("base_key_expr").and_then(Item::as_str).context("missing AI route")?)?.to_owned();
		ensure!(route != "un-motion/frame", "shared default route on AI link {}", name.get());
		if !z.contains_key("subject_id") {
			z.insert("subject_id", toml_edit::value(uuid::Uuid::new_v4().to_string()));
		}
		let id = z.get("subject_id").and_then(Item::as_str).context("invalid subject_id")?;
		ensure!(!id.trim().is_empty() && !id.chars().any(char::is_control), "invalid subject id");
		ensure!(
			b.ids.insert(id.to_owned()) && b.routes.insert(route, id.to_owned()).is_none(),
			"duplicate AI identity or route at {}",
			name.get()
		);
	}
	Ok(())
}
fn bind(t: &mut dyn TableLike, field: &str, b: &Bindings) -> Result<()> {
	let Some(v) = t.get(field) else { return Ok(()) };
	let route = key(v.as_str().context("expected a route")?)?;
	let Some(id) = b.routes.get(route) else { return Ok(()) };
	ensure!(
		t.get("lan_enabled").is_none_or(|x| x.as_bool() == Some(false))
			&& t.get("connect").is_none_or(|x| x.as_str().is_some_and(|s| s.trim().is_empty())),
		"external route requires explicit assignment"
	);
	if let Some(existing) = t.get("subject_id") {
		ensure!(existing.as_str() == Some(id), "conflicting subject assignment")
	} else {
		t.insert("subject_id", toml_edit::value(id.clone()));
	}
	Ok(())
}

fn config(kind: Kind, input: &[u8], b: &mut Bindings) -> Result<Vec<u8>> {
	let text = std::str::from_utf8(input)?;
	let mut d = text.parse::<DocumentMut>().map_err(|_| anyhow::anyhow!("invalid TOML"))?;
	let original = d.to_string();
	let root = d.as_table_mut();
	match kind {
		Kind::Motion => {
			motion(root, b)?;
			if let Some(list) = root.get_mut("profiles") {
				each(list, |t| motion(t, b))?
			}
		}
		Kind::Connect => connect(root, b)?,
		Kind::Avatar => {
			if let Some(receiver) = table(root, &["motion", "unmotion_zenoh"])? {
				if let Some(list) = receiver.get_mut("subscriptions")
					&& !list.as_array().is_some_and(|a| a.is_empty())
				{
					each(list, |entry| bind(entry, "id", b))?;
				} else {
					bind(receiver, "key", b)?;
					// The native renderer and its runtime command read identities on
					// subscription rows. Keep the original scalar key for old readers.
					if let (Some(key), Some(id)) = (
						receiver.get("key").and_then(Item::as_str),
						receiver.get("subject_id").and_then(Item::as_str),
					) {
						let mut row = toml_edit::InlineTable::new();
						row.insert("id", Value::from(key));
						row.insert("subject_id", Value::from(id));
						let mut rows = toml_edit::Array::new();
						rows.push(row);
						receiver.insert("subscriptions", toml_edit::value(rows));
					}
				}
			}
		}
		Kind::Tracker => {
			if let Some(t) = table(root, &["input"])?
				&& let Some(v) = t.get("unmf_z_key")
			{
				let route = v.as_str().context("expected an input key")?;
				if !route.trim().is_empty() {
					ensure!(!b.routes.contains_key(key(route)?), "companion route cannot drive the tracker")
				}
			}
		}
		Kind::Graph => graph::upgrade(root)?,
		_ => unreachable!(),
	}
	let mut out = d.to_string();
	if out == original {
		return Ok(input.to_vec());
	}
	if text.contains("\r\n") {
		out = out.replace("\r\n", "\n").replace('\n', "\r\n")
	}
	Ok(out.into_bytes())
}

fn single(a: asset::Imported) -> Result<asset::Imported> {
	ensure!(a.separate_speech.is_none(), "two mouth tracks require separate streams");
	Ok(a)
}
fn convert(kind: Kind, input: &[u8], b: &mut Bindings) -> Result<Vec<u8>> {
	match kind {
		Kind::DeNoise => {
			// The helper is a local Voice source. No transport endpoint belongs in service.json.
			let settings: serde_json::Value = serde_json::from_slice(input)?;
			ensure!(
				settings.get("version").and_then(|v| v.as_u64()) == Some(1),
				"unsupported DeNoise settings"
			);
			for name in ["avatar", "mute", "run"] {
				ensure!(settings.get(name).is_none_or(|v| v.is_boolean()), "invalid DeNoise flag {name}");
			}
			Ok(input.to_vec())
		}
		Kind::Pose => {
			let a = single(asset::json(input)?)?;
			if a.original_version.starts_with("2.") && a.cleared_indices == 0 {
				return Ok(input.to_vec());
			}
			let mut raw: serde_json::Value = serde_json::from_slice(input)?;
			let new = serde_json::to_value(&a.frame)?;
			// Preserve additional object fields, even in the header and individual bones.
			merge(&mut raw, new)?;
			ensure!(asset::json(&serde_json::to_vec(&raw)?)?.frame == a.frame, "pose readback mismatch");
			Ok(serde_json::to_vec_pretty(&raw)?)
		}
		Kind::JsonLines => {
			let mut out = Vec::new();
			for (i, row) in std::str::from_utf8(input)?.lines().enumerate() {
				let data = convert(Kind::Pose, row.as_bytes(), b).with_context(|| format!("line {}", i + 1))?;
				serde_json::to_writer(&mut out, &serde_json::from_slice::<serde_json::Value>(&data)?)?;
				out.push(b'\n');
			}
			Ok(out)
		}
		Kind::Framed => {
			let mut out = Vec::new();
			for entry in asset::recording(input)? {
				let a = single(entry)?;
				let bytes = rmp_serde::to_vec_named(&a.frame)?;
				out.extend(u32::try_from(bytes.len())?.to_le_bytes());
				out.extend(bytes);
			}
			Ok(out)
		}
		_ => config(kind, input, b),
	}
}
fn merge(old: &mut serde_json::Value, new: serde_json::Value) -> Result<()> {
	use serde_json::Value::*;
	match (old, new) {
		(Object(a), Object(b)) => {
			for (k, v) in b {
				merge(a.entry(k).or_insert(Null), v)?
			}
		}
		(Array(a), Array(b)) if a.len() == b.len() => {
			for (x, y) in a.iter_mut().zip(b) {
				merge(x, y)?
			}
		}
		(slot, v) => *slot = v,
	}
	Ok(())
}

/// Plan the complete selected group. A rejected group produces no partial output.
pub fn plan(files: &[(Kind, Vec<u8>)]) -> Result<Vec<Vec<u8>>> {
	fn once(files: &[(Kind, Vec<u8>)]) -> Result<Vec<Vec<u8>>> {
		let mut b = Bindings::default();
		let mut out = vec![vec![]; files.len()];
		for first in [true, false] {
			for (i, (kind, input)) in files.iter().enumerate() {
				if first == (*kind == Kind::Connect) {
					out[i] = convert(*kind, input, &mut b).with_context(|| format!("input {i} ({kind:?})"))?;
				}
			}
		}
		Ok(out)
	}
	let result = once(files)?;
	let check: Vec<_> = files.iter().zip(&result).map(|((k, _), data)| (*k, data.clone())).collect();
	ensure!(once(&check)? == result, "non-idempotent migration");
	Ok(result)
}

/// Generate a sidecar for explicit group activation only. The caller controls
/// where to install it and must retain the previous generation for rollback.
fn local_routes(files: &[(Kind, Vec<u8>)]) -> Result<Vec<u8>> {
	use sha2::{Digest, Sha256};
	let migrated = plan(files)?;
	ensure!(
		files.iter().map(|(_, input)| input).eq(migrated.iter()),
		"prepare the settings group before exporting routes"
	);
	let mut b = Bindings::default();
	for k in [Kind::Connect, Kind::Motion] {
		for ((kind, _), data) in files.iter().zip(&migrated) {
			if *kind == k {
				config(k, data, &mut b)?;
			}
		}
	}
	let mut map = BTreeMap::new();
	for (topic, subject) in b.routes.iter().map(|(k, v)| (k, Some(v))).chain(b.owners.iter().map(|k| (k, None))) {
		ensure!(
			topic.len() <= 255
				&& topic
					.split('/')
					.all(|s| !s.is_empty() && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))),
			"unsupported local topic"
		);
		let digest = format!("{:x}", Sha256::digest(topic.as_bytes()));
		let mut row = serde_json::json!({"endpoint":format!("mf-{}",&digest[..32])});
		if let Some(id) = subject {
			row["subject_id"] = serde_json::json!(id);
		}
		map.insert(topic, row);
	}
	Ok(serde_json::to_vec_pretty(&map)?)
}

#[cfg(test)]
mod tests;
