use std::path::Path;

use forge_contracts::plugin::{Description, DescriptionError};

use crate::error::Error;

pub(crate) fn parse_description(path: &Path, stdout: &[u8]) -> Result<Description, Error> {
    Description::parse(stdout).map_err(|error| match error {
        DescriptionError::Invalid(source) => Error::InvalidDescription {
            path: path.to_path_buf(),
            source,
        },
        DescriptionError::Contract { found } => Error::Contract {
            path: path.to_path_buf(),
            found,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_contract_is_refused_naming_both_versions() {
        let error = parse_description(Path::new("forge-x"), br#"{"contract":2}"#).unwrap_err();
        assert_eq!(
            error.to_string(),
            "forge-x follows forge contract 2, and this forge follows contract 1: update the command or forge"
        );
    }

    #[test]
    fn a_description_without_summary_is_invalid() {
        let error =
            parse_description(Path::new("forge-x"), br#"{"contract":1,"name":"x"}"#).unwrap_err();
        assert!(matches!(error, Error::InvalidDescription { .. }));
    }
}
