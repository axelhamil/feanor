use forge_kit::{Pattern, PatternInvalid, Revision};

pub(crate) static SSH_URL: Pattern = Pattern::new(r"^ssh://([^@/]+@)?([^/:]+)(:[0-9]+)?/(.+)$");
pub(crate) static SCP_LIKE: Pattern = Pattern::new(r"^([^@/:]+@)?([^/:]+):(.+)$");

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    Source { source: String, to: Revision },
    Refused(Vec<String>),
    Waiting,
    Unreachable,
}

pub(crate) fn over_https(url: &str) -> Result<String, PatternInvalid> {
    if let Some([host, path]) = groups(&SSH_URL, url, [2, 4])? {
        return Ok(format!("https://{host}/{path}"));
    }
    if !url.contains("://")
        && let Some([host, path]) = groups(&SCP_LIKE, url, [2, 3])?
    {
        return Ok(format!(
            "https://{host}/{}",
            path.strip_prefix('/').unwrap_or(path)
        ));
    }
    Ok(url.to_owned())
}

fn groups<'a>(
    pattern: &Pattern,
    url: &'a str,
    [first, second]: [usize; 2],
) -> Result<Option<[&'a str; 2]>, PatternInvalid> {
    let Some(captures) = pattern.captures(url)? else {
        return Ok(None);
    };
    let group = |index: usize| captures.get(index).map(|found| found.as_str());
    Ok(group(first)
        .zip(group(second))
        .map(|(first, second)| [first, second]))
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
            ("ssh://host:port/x", "ssh://host:port/x"),
        ];

        for (url, expected) in cases {
            assert_eq!(over_https(url).unwrap(), expected, "{url}");
        }
    }
}
