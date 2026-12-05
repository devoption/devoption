use std::collections::BTreeMap;
use std::io::{Read, Take};
use std::path::PathBuf;

use flate2::read::GzDecoder;
use laravel::model::create;
use serde::{Deserialize, Serialize};
use tar::Archive;

use crate::models::{CargoPackage, CargoVersion, PipelineArtifact, Repository};

const DEFAULT_INDEX: &str = "https://github.com/rust-lang/crates.io-index";
const MAX_SCAN_BYTES: u64 = 64 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

#[derive(Serialize)]
pub struct IndexEntry {
    pub name: String,
    pub vers: String,
    deps: Vec<IndexDependency>,
    features: BTreeMap<String, Vec<String>>,
    cksum: String,
    yanked: bool,
    links: Option<String>,
    rust_version: Option<String>,
}

#[derive(Serialize)]
struct IndexDependency {
    name: String,
    package: Option<String>,
    req: String,
    features: Vec<String>,
    optional: bool,
    default_features: bool,
    target: Option<String>,
    kind: &'static str,
    registry: Option<String>,
}

#[derive(Deserialize)]
struct Manifest {
    package: Package,
    #[serde(default)]
    features: BTreeMap<String, Vec<String>>,
    #[serde(flatten)]
    direct: Dependencies,
    #[serde(default)]
    target: BTreeMap<String, Dependencies>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Package {
    name: String,
    version: String,
    links: Option<String>,
    rust_version: Option<String>,
    publish: Option<Publish>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Publish {
    Toggle(bool),
    Registries(Vec<String>),
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "kebab-case")]
struct Dependencies {
    dependencies: BTreeMap<String, Dependency>,
    build_dependencies: BTreeMap<String, Dependency>,
    dev_dependencies: BTreeMap<String, Dependency>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Dependency {
    Requirement(String),
    Table(DependencyTable),
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "kebab-case")]
struct DependencyTable {
    version: Option<String>,
    package: Option<String>,
    features: Vec<String>,
    optional: bool,
    default_features: Option<bool>,
    registry_index: Option<String>,
    registry: Option<String>,
    git: Option<String>,
    path: Option<String>,
}

pub fn index_url(origin: &str, organization_id: u64) -> String {
    format!(
        "sparse+{}/api/cargo/{organization_id}/index/",
        origin.trim_end_matches('/')
    )
}

pub fn valid_name(name: &str) -> bool {
    name.len() <= 64
        && name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub fn name_key(name: &str) -> String {
    name.to_ascii_lowercase().replace('_', "-")
}

pub fn index_path(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    match name.len() {
        1 | 2 => format!("{}/{name}", name.len()),
        3 => format!("3/{}/{name}", &name[..1]),
        _ => format!("{}/{}/{name}", &name[..2], &name[2..4]),
    }
}

pub async fn read_index_entry(path: PathBuf, digest: String, index: String) -> laravel::Result<IndexEntry> {
    tokio::task::spawn_blocking(move || {
        let reader = GzDecoder::new(std::fs::File::open(path)?).take(MAX_SCAN_BYTES);
        let (manifest_path, manifest) = read_manifest(reader)?;
        let package = manifest.package;
        if !valid_name(&package.name)
            || semver::Version::parse(&package.version).is_err()
            || manifest_path != format!("{}-{}/Cargo.toml", package.name, package.version)
        {
            return Err(laravel::Error::msg(
                "Invalid packaged crate name, version, or manifest path.",
            ));
        }
        match package.publish {
            Some(Publish::Toggle(false)) => return Err(laravel::Error::msg("The crate disallows publication.")),
            Some(Publish::Registries(names)) if !names.iter().any(|name| name == "devoption") => {
                return Err(laravel::Error::msg(
                    "The crate does not allow publication to the devoption registry.",
                ));
            }
            _ => (),
        }
        let mut deps = Vec::new();
        manifest.direct.append_to(&mut deps, None, &index)?;
        for (target, dependencies) in manifest.target {
            dependencies.append_to(&mut deps, Some(&target), &index)?;
        }
        Ok(IndexEntry {
            name: package.name,
            vers: package.version,
            deps,
            features: manifest.features,
            cksum: digest,
            yanked: false,
            links: package.links,
            rust_version: package.rust_version,
        })
    })
    .await?
}

fn read_manifest(reader: Take<impl Read>) -> laravel::Result<(String, Manifest)> {
    for file in Archive::new(reader).entries()? {
        let mut file = file?;
        let path = file.path()?;
        let Some(path) = path.to_str() else { continue };
        let Some((directory, name)) = path.split_once('/') else {
            continue;
        };
        if directory.is_empty() || name != "Cargo.toml" {
            continue;
        }
        if !file.header().entry_type().is_file() || file.size() > MAX_MANIFEST_BYTES {
            return Err(laravel::Error::msg("Invalid or oversized packaged Cargo.toml."));
        }
        let path = path.to_owned();
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        let manifest = toml::from_str(&text).map_err(|_| laravel::Error::msg("Invalid packaged Cargo.toml."))?;
        return Ok((path, manifest));
    }
    Err(laravel::Error::msg("No Cargo.toml in the bounded package scan."))
}

impl Dependencies {
    fn append_to(self, output: &mut Vec<IndexDependency>, target: Option<&str>, index: &str) -> laravel::Result<()> {
        for (kind, group) in [
            ("normal", self.dependencies),
            ("build", self.build_dependencies),
            ("dev", self.dev_dependencies),
        ] {
            for (name, dependency) in group {
                let fields = match dependency {
                    Dependency::Requirement(version) => DependencyTable {
                        version: Some(version),
                        ..Default::default()
                    },
                    Dependency::Table(fields) => fields,
                };
                let Some(req) = fields.version.filter(|req| semver::VersionReq::parse(req).is_ok()) else {
                    return Err(laravel::Error::msg(
                        "Every indexed dependency must specify a registry version.",
                    ));
                };
                if fields.git.is_some() || fields.path.is_some() || fields.registry.is_some() {
                    return Err(laravel::Error::msg(
                        "The normalized package contains an unresolved dependency source.",
                    ));
                }
                let registry = match fields.registry_index {
                    Some(url) if url == index => None,
                    Some(url) if url.starts_with("https://") || url.starts_with("sparse+https://") => Some(url),
                    Some(_) => return Err(laravel::Error::msg("Unsupported dependency registry URL.")),
                    None => Some(DEFAULT_INDEX.to_owned()),
                };
                output.push(IndexDependency {
                    name,
                    package: fields.package,
                    req,
                    features: fields.features,
                    optional: fields.optional,
                    default_features: fields.default_features.unwrap_or(true),
                    target: target.map(str::to_owned),
                    kind,
                    registry,
                });
            }
        }
        Ok(())
    }
}

pub async fn claim_package(repository: &Repository, entry: &IndexEntry) -> laravel::Result<Option<CargoPackage>> {
    let key = name_key(&entry.name);
    let lookup = CargoPackage::organization_id.eq(repository.organization_id) & CargoPackage::name_key.eq(&key);
    let package = if let Some(package) = CargoPackage::first_where(lookup.clone()).await? {
        package
    } else {
        match create!(CargoPackage {
            organization_id: repository.organization_id,
            repository_id: Some(repository.id),
            name: &entry.name,
            name_key: &key,
        })
        .await
        {
            Ok(package) => package,
            Err(error) if laravel::db::is_unique_violation(&error) => {
                CargoPackage::first_where(lookup).await?.ok_or(error)?
            }
            Err(error) => return Err(error),
        }
    };
    Ok((package.repository_id == Some(repository.id) && package.name == entry.name).then_some(package))
}

pub async fn publish(
    package: &CargoPackage,
    release_id: u64,
    artifact: &PipelineArtifact,
    entry: &IndexEntry,
) -> laravel::Result<()> {
    create!(CargoVersion {
        cargo_package_id: package.id,
        release_id: Some(release_id),
        artifact_id: Some(artifact.id),
        version: &entry.vers,
        index_entry: laravel::db::Json(serde_json::to_value(entry)?),
    })
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_aliases_features_targets_and_registry_origins() -> laravel::Result<()> {
        let index = "sparse+https://example.test/api/cargo/1/index/";
        let mut manifest: Manifest = toml::from_str(&format!(
            r#"
            [package]
            name = "example"
            version = "1.0.0"

            [features]
            extras = ["dep:web"]

            [dependencies]
            log = "0.4"

            [target.'cfg(unix)'.dependencies.web]
            package = "network-lib"
            version = "^2"
            optional = true
            default-features = false
            features = ["tls"]
            registry-index = "{index}"
        "#
        ))
        .unwrap();
        let mut dependencies = Vec::new();
        manifest.direct.append_to(&mut dependencies, None, index)?;
        manifest
            .target
            .remove("cfg(unix)")
            .unwrap()
            .append_to(&mut dependencies, Some("cfg(unix)"), index)?;
        let deps = serde_json::to_value(dependencies)?;
        assert_eq!(deps[0]["registry"], DEFAULT_INDEX);
        assert_eq!(deps[1]["name"], "web");
        assert_eq!(deps[1]["package"], "network-lib");
        assert_eq!(deps[1]["registry"], serde_json::Value::Null);
        assert_eq!(deps[1]["target"], "cfg(unix)");
        assert_eq!(deps[1]["default_features"], false);
        assert_eq!(deps[1]["features"][0], "tls");
        assert_eq!(manifest.features["extras"], ["dep:web"]);
        Ok(())
    }
}
