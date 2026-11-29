use crate::catalog::{valid_id, valid_version};

/// `mako://install/<id>@<version>` to `(id, version)`. Anything else is `None`.
pub fn parse_install_link(link: &str) -> Option<(String, String)> {
    let rest = link.strip_prefix("mako://install/")?;
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let (id, version) = rest.split_once('@')?;
    (valid_id(id) && valid_version(version)).then(|| (id.to_owned(), version.to_owned()))
}
