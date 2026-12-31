use feanor_contracts::auto_upgrade::urls::{UrlsInvalid, scp_like};
use feanor_kit::{Pattern, Revision};

pub(crate) static SSH_URL: Pattern = Pattern::new(r"^ssh://([^@/]+@)?([^/:]+)(:[0-9]+)?/(.+)$");

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    Source { source: String, to: Revision },
    Refused(Vec<String>),
    Waiting,
    Unreachable,
}

pub(crate) fn over_https(url: &str) -> Result<String, UrlsInvalid> {
    if let Some(captures) = SSH_URL.captures(url)?
        && let Some((host, path)) = captures.get(2).zip(captures.get(4))
    {
        return Ok(format!("https://{}/{}", host.as_str(), path.as_str()));
    }
    if let Some((host, path)) = scp_like(url)? {
        return Ok(format!(
            "https://{host}/{}",
            path.strip_prefix('/').unwrap_or(path)
        ));
    }
    Ok(url.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_and_scp_like_urls_are_fetched_over_https() {
        let cases = [
            (
                "ssh://git@github.com/alice/nixos.git",
                "https://github.com/alice/nixos.git",
            ),
            (
                "ssh://github.com:22/alice/nixos.git",
                "https://github.com/alice/nixos.git",
            ),
            (
                "git@github.com:alice/nixos.git",
                "https://github.com/alice/nixos.git",
            ),
            ("nas:/srv/mirror.git", "https://nas/srv/mirror.git"),
            (
                "https://codeberg.org/alice/nixos.git",
                "https://codeberg.org/alice/nixos.git",
            ),
            ("file:///srv/mirror.git", "file:///srv/mirror.git"),
            ("/srv/mirror.git", "/srv/mirror.git"),
            (
                "ssh://git@git.example.org:22/alice/nixos.git",
                "https://git.example.org/alice/nixos.git",
            ),
            (
                "https://alice@git.example.org:8443/alice/nixos.git",
                "https://alice@git.example.org:8443/alice/nixos.git",
            ),
            ("ssh://host:port/x", "ssh://host:port/x"),
        ];

        for (url, expected) in cases {
            assert_eq!(over_https(url).unwrap(), expected, "{url}");
        }
    }
}
