//! Offline generation for an explicitly selected set of files in one private local directory.
//! The host owns exclusive access and stops writers. Original paths are never replaced.
use super::*;
use sha2::{Digest, Sha256};
use std::{
	fs,
	io::Write,
	path::{Component, Path, PathBuf},
};

const ACTIVE: &str = ".unmf-active";
const MARKER: &str = ".unmf-manifest";
fn digest(b: &[u8]) -> String {
	format!("{:x}", Sha256::digest(b))
}
fn ordinary(m: &fs::Metadata) -> Result<()> {
	ensure!(!m.is_symlink(), "linked input");
	#[cfg(windows)]
	{
		use std::os::windows::fs::MetadataExt;
		ensure!(m.file_attributes() & 0x400 == 0, "reparse point");
	}
	Ok(())
}
fn safe(root: &Path, rel: &Path) -> Result<PathBuf> {
	ensure!(!rel.as_os_str().is_empty() && !rel.to_string_lossy().contains(':'), "invalid name");
	let mut path = root.to_owned();
	for c in rel.components() {
		let Component::Normal(name) = c else {
			bail!("expected relative name")
		};
		ensure!(!name.to_string_lossy().to_ascii_lowercase().starts_with(".unmf-"), "reserved name");
		path.push(name);
		ordinary(&fs::symlink_metadata(&path)?)?;
	}
	ensure!(path.is_file(), "not a file");
	Ok(path)
}
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
	let mut f = fs::File::create_new(path)?;
	f.write_all(bytes)?;
	f.sync_all()?;
	drop(f);
	ensure!(fs::read(path)? == bytes, "readback mismatch");
	Ok(())
}
fn directory(root: &Path) -> Result<bool> {
	match fs::symlink_metadata(root) {
		Ok(m) => {
			ordinary(&m)?;
			ensure!(m.is_dir(), "unsafe generation");
			Ok(true)
		}
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
		Err(e) => Err(e.into()),
	}
}
/// Returns the directory for this whole group. If a committed generation has been
/// modified or lost a member, fail closed. Never mix old and new paths.
pub fn selected(root: &Path, group: &[(Kind, PathBuf)]) -> Result<PathBuf> {
	ensure!(directory(root)?, "missing root");
	let active = root.join(ACTIVE);
	if !directory(&active)? {
		return Ok(root.to_owned());
	}
	ordinary(&fs::symlink_metadata(active.join(MARKER))?)?;
	let manifest: Vec<(String, PathBuf, String, String)> = serde_json::from_slice(&fs::read(active.join(MARKER))?)?;
	ensure!(manifest.len() == group.len(), "file set changed");
	for ((kind, name), (k, p, old, new)) in group.iter().zip(&manifest) {
		ensure!(format!("{kind:?}") == *k && name == p, "different input group");
		ensure!(digest(&fs::read(safe(root, name)?)?) == *old, "original changed");
		ensure!(digest(&fs::read(safe(&active, name)?)?) == *new, "generated file changed");
	}
	Ok(active)
}
/// Staging is invisible to readers until the final same-directory rename.
pub fn prepare(root: &Path, group: &[(Kind, PathBuf)]) -> Result<PathBuf> {
	let active = selected(root, group)?;
	if active != root {
		return Ok(active);
	}
	let mut data = Vec::new();
	for (kind, name) in group {
		data.push((*kind, fs::read(safe(root, name)?)?))
	}
	let result = plan(&data)?;
	if data.iter().map(|d| &d.1).eq(&result) {
		return Ok(root.to_owned());
	}
	let stage = root.join(format!(".unmf-staging-{}", uuid::Uuid::new_v4()));
	fs::create_dir(&stage)?;
	let mut manifest = Vec::new();
	for (((kind, name), (_, old)), new) in group.iter().zip(&data).zip(&result) {
		let path = stage.join(name);
		fs::create_dir_all(path.parent().context("missing parent")?)?;
		write(&path, new)?;
		manifest.push((format!("{kind:?}"), name, digest(old), digest(new)));
	}
	write(&stage.join(MARKER), &serde_json::to_vec(&manifest)?)?;
	for ((_, name), (_, old)) in group.iter().zip(&data) {
		ensure!(fs::read(safe(root, name)?)? == *old, "source changed while preparing")
	}
	let destination = root.join(ACTIVE);
	ensure!(!directory(&destination)?, "another migration committed");
	fs::rename(stage, &destination)?;
	selected(root, group)
}
/// Keep both generations, including any subsequent edits. Reactivation is an explicit host decision.
pub fn rollback(root: &Path, group: &[(Kind, PathBuf)]) -> Result<Option<PathBuf>> {
	let active = selected(root, group)?;
	if active == root {
		return Ok(None);
	}
	let saved = root.join(format!(".unmf-previous-{}", uuid::Uuid::new_v4()));
	fs::rename(active, &saved)?;
	Ok(Some(saved))
}

/// Build local endpoint bindings from the same group as the staged settings.
/// The installation choice belongs to the host. Never overwrite an active group.
pub fn export_routes(root: &Path, group: &[(Kind, PathBuf)], destination: &Path) -> Result<()> {
	let active = selected(root, group)?;
	let data = group
		.iter()
		.map(|(kind, name)| Ok((*kind, fs::read(safe(&active, name)?)?)))
		.collect::<Result<Vec<_>>>()?;
	let bytes = local_routes(&data)?;
	write(destination, &bytes)
}
