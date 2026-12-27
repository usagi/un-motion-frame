use super::*;
const FEATURES: [&str; 6] = [
	"flowgraph.ingress.unmfz",
	"flowgraph.unmfz.publish",
	"flowgraph.unmfz.resolve_endpoint",
	"flowgraph.unmfz.subscribe",
	"flowgraph.avatar.intent_play_unmfz",
	"flowgraph.avatar.pose_asset_play_unmfz",
];

fn field<'a>(t: &'a dyn TableLike, k: &str) -> Result<&'a str> {
	t.get(k).and_then(Item::as_str).context("invalid graph field")
}
pub(super) fn upgrade(root: &mut dyn TableLike) -> Result<()> {
	let mut edges = Vec::new();
	if let Some(list) = root.get_mut("edges") {
		each(list, |e| {
			edges.push((field(e, "from")?.to_owned(), field(e, "to")?.to_owned()));
			Ok(())
		})?
	}
	let Some(nodes) = root.get_mut("nodes") else { return Ok(()) };
	let mut targets = HashSet::new();
	let mut literals = HashSet::new();
	let mut ids = HashSet::new();
	each(nodes, |n| {
		let id = field(n, "id")?;
		ensure!(!id.contains(':') && ids.insert(id.to_owned()), "ambiguous graph node");
		let feature = field(n, "feature")?;
		if FEATURES.contains(&feature) {
			targets.insert(format!("{id}:schema_major"));
		}
		if feature == "flowgraph.literal.int" {
			literals.insert(format!("{id}:value"));
		}
		Ok(())
	})?;
	let mut edit = HashSet::new();
	let mut wired = HashSet::new();
	for (src, dst) in &edges {
		if !targets.contains(dst) {
			continue;
		}
		ensure!(wired.insert(dst) && literals.contains(src), "dynamic or ambiguous version at {dst}");
		ensure!(
			edges.iter().all(|(s, d)| s != src || targets.contains(d)),
			"version shares a literal with another operation at {src}"
		);
		edit.insert(src);
	}
	each(nodes, |n| {
		let id = field(n, "id")?.to_owned();
		if edit.contains(&format!("{id}:value")) {
			let props = table(n, &["properties"])?.context("missing version literal")?;
			ensure!(props.contains_key("value"), "missing version at {id}");
			major(props, "value")?;
		} else if targets.contains(&format!("{id}:schema_major"))
			&& let Some(props) = table(n, &["properties"])?
		{
			major(props, "schema_major")?;
		}
		Ok(())
	})
}
