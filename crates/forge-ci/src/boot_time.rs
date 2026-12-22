use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;

use forge_kit::{Coded, Commands, Exit, Files, Invocation, Machine, ProviderFailure, Storage};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::jobs::{self, EVALUATION_OUTPUT_LIMIT, EVALUATION_TIMEOUT};
use crate::model::HostChecks;

const RECORD: &str = "boot-time.json";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ci-boot-time: cannot evaluate {installable}")]
    Evaluation { installable: String, exit: Exit },
    #[error("ci-boot-time: {installable} is not what this version reads: {source}")]
    Evaluated {
        installable: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("ci-boot-time: the boot time of {host} is not valid: {source}")]
    Record {
        host: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("ci-boot-time: {0}")]
    Files(#[from] ProviderFailure),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Evaluation { .. } => "CI_BOOT_TIME_EVALUATION_PROVIDER_FAILURE",
            Self::Evaluated { .. } => "CI_BOOT_TIME_EVALUATION_INVALID",
            Self::Record { .. } => "CI_BOOT_TIME_RECORD_INVALID",
            Self::Files(_) => "CI_BOOT_TIME_FILES_PROVIDER_FAILURE",
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::Evaluation { exit, .. } => *exit,
            _ => Exit::of_code(self.code()),
        }
    }
}

fn failed(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> ProviderFailure {
    let path = path.to_path_buf();
    move |source| ProviderFailure {
        action,
        path,
        source,
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    total: Value,
    userspace: Value,
}

#[derive(Default)]
struct Records(Vec<(String, Record)>);

impl Serialize for Records {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(host, record)| (host, record)))
    }
}

struct BootTest {
    system: String,
    host: String,
}

struct Reader<'a> {
    flake: &'a str,
    machine: &'a Machine,
}

impl Reader<'_> {
    fn ci<T: DeserializeOwned>(&self, attr: &str) -> Result<T, Error> {
        let installable = format!("{}#ci.{attr}", self.flake);
        let json = jobs::eval(self.machine, &["--json", &installable]).map_err(|exit| {
            Error::Evaluation {
                installable: installable.clone(),
                exit,
            }
        })?;
        serde_json::from_str(&json).map_err(|source| Error::Evaluated {
            installable,
            source,
        })
    }

    fn boot_tests(&self) -> Result<Vec<BootTest>, Error> {
        let hosts: BTreeMap<String, Vec<String>> = self.ci("hosts")?;
        let checks: HostChecks = self.ci("hostChecks")?;
        let boots = |host: &String| {
            checks
                .get(host)
                .is_some_and(|checks| checks.contains(&format!("{host}-boots")))
        };

        Ok(hosts
            .into_iter()
            .flat_map(|(system, hosts)| {
                hosts.into_iter().map(move |host| BootTest {
                    system: system.clone(),
                    host,
                })
            })
            .filter(|test| boots(&test.host))
            .collect())
    }

    fn cached(&self, BootTest { system, host }: &BootTest) -> Option<String> {
        let installable = format!("{}#checks.{system}.{host}-boots", self.flake);
        let nix_build = Invocation::new(
            "nix",
            &[
                "build",
                "--no-link",
                "--print-out-paths",
                "--max-jobs",
                "0",
                &installable,
            ],
        )
        .timeout(EVALUATION_TIMEOUT)
        .output_limit(EVALUATION_OUTPUT_LIMIT);
        let built = self.machine.run(&nix_build).ok()?;
        built.succeeded().then(|| built.line().to_owned())
    }

    fn record(&self, test: &BootTest, err: &mut dyn Write) -> Result<Option<Record>, Error> {
        let host = &test.host;
        let Some(built) = self.cached(test) else {
            let _ = writeln!(err, "{host}: not in the binary cache");
            return Ok(None);
        };

        let file = Path::new(&built).join(RECORD);
        let json = match self.machine.read(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let _ = writeln!(err, "{host}: the boot test recorded no boot time");
                return Ok(None);
            }
            read => read.map_err(failed("read", &file))?,
        };
        serde_json::from_slice(&json)
            .map(Some)
            .map_err(|source| Error::Record {
                host: host.clone(),
                source,
            })
    }

    fn read_into(
        &self,
        records: &mut Records,
        tests: Vec<BootTest>,
        err: &mut dyn Write,
    ) -> Result<(), Error> {
        for test in tests {
            if let Some(record) = self.record(&test, err)? {
                records.0.push((test.host, record));
            }
        }
        Ok(())
    }
}

fn write(records: &Records, file: &Path, storage: &dyn Storage) -> Result<String, ProviderFailure> {
    serde_json::to_string_pretty(records)
        .map_err(io::Error::from)
        .map(|json| json + "\n")
        .and_then(|json| storage.write(file, json.as_bytes()).map(|()| json))
        .map_err(failed("write", file))
}

pub fn run(
    flake: &str,
    out_dir: &Path,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    machine
        .create_dirs(out_dir)
        .map_err(failed("create", out_dir))?;
    let reader = Reader { flake, machine };
    let tests = reader.boot_tests()?;

    let mut records = Records::default();
    let read = reader.read_into(&mut records, tests, err);
    let written = write(&records, &out_dir.join(RECORD), machine)?;
    read?;

    let _ = out.write_all(written.as_bytes());
    Ok(Exit::Success)
}
