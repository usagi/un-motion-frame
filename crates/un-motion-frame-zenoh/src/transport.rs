#[cfg(feature = "zenoh-transport")]
use crate::Error;
/// Compatibility settings. Explicit TCP addresses are never silently redirected.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ZenohSessionConfig {
	listen_endpoints: Option<Vec<String>>,
	connect_endpoints: Option<Vec<String>>,
	multicast_scouting: Option<bool>,
}

impl ZenohSessionConfig {
	pub fn with_listen_endpoint(mut self, endpoint: impl Into<String>) -> Self {
		self.listen_endpoints.get_or_insert_with(Vec::new).push(endpoint.into());
		self
	}

	/// 旧設定の読込み用。明示された旧エンドポイントは接続時に拒否する。
	pub fn with_connect_endpoint(mut self, endpoint: impl Into<String>) -> Self {
		self.connect_endpoints.get_or_insert_with(Vec::new).push(endpoint.into());
		self
	}

	pub fn with_multicast_scouting(mut self, enabled: bool) -> Self {
		self.multicast_scouting = Some(enabled);
		self
	}

	pub fn listen_endpoints(&self) -> Option<&[String]> {
		self.listen_endpoints.as_deref()
	}

	pub fn connect_endpoints(&self) -> Option<&[String]> {
		self.connect_endpoints.as_deref()
	}

	pub fn multicast_scouting(&self) -> Option<bool> {
		self.multicast_scouting
	}

	#[cfg(feature = "zenoh-transport")]
	pub(crate) fn open_link(&self) -> Result<un_link_session::Session, Error> {
		if self.connect_endpoints.as_ref().is_some_and(|v| !v.is_empty())
			|| self.listen_endpoints.as_ref().is_some_and(|v| !v.is_empty())
			|| self.multicast_scouting == Some(true)
		{
			return Err(Error::transport("invalid Zenoh connect endpoints: use a paired UNLink endpoint"));
		}
		un_link_session::local::open(un_link_session::local::Role::Sender, None)
			.map(|o| o.session)
			.map_err(Error::transport)
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	use crate::DEFAULT_UNMFZ_TCP_PORT;

	#[test]
	fn default_preserves_all_zenoh_defaults() {
		let config = ZenohSessionConfig::default();
		assert_eq!(config.listen_endpoints(), None);
		assert_eq!(config.connect_endpoints(), None);
		assert_eq!(config.multicast_scouting(), None);
	}

	#[test]
	fn builder_keeps_explicit_connection_policy() {
		let listen = format!("tcp/0.0.0.0:{DEFAULT_UNMFZ_TCP_PORT}");
		let connect = format!("tcp/192.0.2.10:{DEFAULT_UNMFZ_TCP_PORT}");
		let config = ZenohSessionConfig::default()
			.with_listen_endpoint(&listen)
			.with_connect_endpoint(&connect)
			.with_multicast_scouting(false);

		assert_eq!(config.listen_endpoints(), Some([listen].as_slice()));
		assert_eq!(config.connect_endpoints(), Some([connect].as_slice()));
		assert_eq!(config.multicast_scouting(), Some(false));
	}

	#[cfg(feature = "zenoh-transport")]
	#[test]
	fn invalid_endpoint_is_rejected_before_opening_session() {
		let error = ZenohSessionConfig::default()
			.with_connect_endpoint("not an endpoint")
			.open_link()
			.expect_err("invalid endpoint");
		assert!(error.to_string().contains("invalid Zenoh connect endpoints"));
	}
}
