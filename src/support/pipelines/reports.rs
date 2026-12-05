use std::path::Path;

use serde::{Deserialize, Serialize};
use tokio::{fs, io::AsyncReadExt};

use crate::models::PipelineArtifact;

use super::registry;

const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_ROWS: usize = 2_000;

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case", rename_all_fields = "camelCase")]
enum Report<T> {
    Missing,
    Unavailable { artifact_id: u64 },
    Ready { artifact_id: u64, data: T },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunReports {
    dependencies: Report<Inventory>,
    vulnerabilities: Report<Scan>,
    coverage: Report<Coverage>,
    tests: Report<Tests>,
    doctests: Report<TestCounts>,
}

pub async fn read(root: &Path, artifacts: &[PipelineArtifact]) -> RunReports {
    RunReports {
        dependencies: load(root, artifacts, "sbom", inventory).await,
        vulnerabilities: load(root, artifacts, "vulnerabilities", scan).await,
        coverage: load(root, artifacts, "coverage", coverage).await,
        tests: load(root, artifacts, "tests", tests).await,
        doctests: load(root, artifacts, "doctests", doctests).await,
    }
}

async fn load<T: Send + 'static>(
    root: &Path,
    artifacts: &[PipelineArtifact],
    role: &str,
    parse: fn(&[u8]) -> Option<T>,
) -> Report<T> {
    let Some(artifact) = artifacts.iter().find(|artifact| artifact.role == role) else {
        return Report::Missing;
    };
    let unavailable = Report::Unavailable {
        artifact_id: artifact.id,
    };
    let Ok(path) = registry::blob_path(root, &artifact.digest) else {
        return unavailable;
    };
    let Ok(meta) = fs::symlink_metadata(&path).await else {
        return unavailable;
    };
    if !meta.is_file() || meta.len() > MAX_BYTES || i64::try_from(meta.len()).ok() != Some(artifact.byte_count) {
        return unavailable;
    }
    let Ok(file) = fs::File::open(&path).await else {
        return unavailable;
    };
    let mut bytes = Vec::new();
    if file.take(MAX_BYTES + 1).read_to_end(&mut bytes).await.is_err() || bytes.len() as u64 != meta.len() {
        return unavailable;
    }
    match tokio::task::spawn_blocking(move || parse(&bytes)).await {
        Ok(Some(data)) => Report::Ready {
            artifact_id: artifact.id,
            data,
        },
        _ => unavailable,
    }
}

fn short(text: &str) -> String {
    text.chars().filter(|value| !value.is_control()).take(300).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sbom {
    bom_format: String,
    #[serde(default)]
    components: Vec<Component>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Component {
    name: String,
    version: Option<String>,
    purl: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    components: Vec<Component>,
}

#[derive(Serialize)]
struct Inventory {
    total: usize,
    components: Vec<Dependency>,
}

#[derive(Serialize)]
struct Dependency {
    name: String,
    version: Option<String>,
    ecosystem: String,
}

fn inventory(bytes: &[u8]) -> Option<Inventory> {
    let bom: Sbom = serde_json::from_slice(bytes).ok()?;
    if bom.bom_format != "CycloneDX" {
        return None;
    }
    let mut pending = bom.components;
    let mut total = 0;
    let mut components = Vec::new();
    while let Some(component) = pending.pop() {
        pending.extend(component.components);
        total += 1;
        if components.len() < MAX_ROWS {
            let ecosystem = component
                .purl
                .as_deref()
                .and_then(|purl| purl.strip_prefix("pkg:"))
                .and_then(|purl| purl.split_once('/'))
                .map(|(kind, _)| kind)
                .unwrap_or(&component.kind);
            components.push(Dependency {
                name: short(&component.name),
                version: component.version.as_deref().map(short),
                ecosystem: short(ecosystem),
            });
        }
    }
    components.sort_unstable_by(|a, b| a.name.cmp(&b.name).then(a.version.cmp(&b.version)));
    Some(Inventory { total, components })
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Trivy {
    schema_version: u64,
    results: Option<Vec<TrivyTarget>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TrivyTarget {
    target: String,
    vulnerabilities: Option<Vec<TrivyFinding>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TrivyFinding {
    #[serde(rename = "VulnerabilityID")]
    id: String,
    pkg_name: String,
    installed_version: String,
    fixed_version: Option<String>,
    severity: String,
    title: Option<String>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Unknown,
}

impl Severity {
    fn parse(value: &str) -> Self {
        match value.to_ascii_uppercase().as_str() {
            "CRITICAL" => Self::Critical,
            "HIGH" => Self::High,
            "MEDIUM" => Self::Medium,
            "LOW" => Self::Low,
            _ => Self::Unknown,
        }
    }
}

#[derive(Serialize)]
struct Scan {
    total: usize,
    targets: usize,
    critical: usize,
    high: usize,
    medium: usize,
    low: usize,
    unknown: usize,
    findings: Vec<Finding>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Finding {
    id: String,
    package: String,
    installed: String,
    fixed: Option<String>,
    severity: Severity,
    title: Option<String>,
    target: String,
}

fn scan(bytes: &[u8]) -> Option<Scan> {
    let scan: Trivy = serde_json::from_slice(bytes).ok()?;
    if scan.schema_version != 2 {
        return None;
    }
    let results = scan.results.unwrap_or_default();
    let mut counts = [0; 5];
    let mut buckets: [Vec<Finding>; 5] = Default::default();
    let targets = results.len();
    for target in results {
        for finding in target.vulnerabilities.unwrap_or_default() {
            let severity = Severity::parse(&finding.severity);
            let i = severity as usize;
            counts[i] += 1;
            if buckets[i].len() < MAX_ROWS {
                buckets[i].push(Finding {
                    id: short(&finding.id),
                    package: short(&finding.pkg_name),
                    installed: short(&finding.installed_version),
                    fixed: finding
                        .fixed_version
                        .as_deref()
                        .filter(|value| !value.trim().is_empty())
                        .map(short),
                    severity,
                    title: finding.title.as_deref().map(short),
                    target: short(&target.target),
                });
            }
        }
    }
    Some(Scan {
        total: counts.iter().sum(),
        targets,
        critical: counts[0],
        high: counts[1],
        medium: counts[2],
        low: counts[3],
        unknown: counts[4],
        findings: buckets.into_iter().flatten().take(MAX_ROWS).collect(),
    })
}

#[derive(Deserialize)]
struct Llvm {
    #[serde(rename = "type")]
    format: String,
    data: Vec<CoverageUnit>,
}

#[derive(Deserialize)]
struct CoverageUnit {
    totals: CoverageMetrics,
    files: Vec<SourceCoverage>,
}

#[derive(Deserialize)]
struct SourceCoverage {
    filename: String,
    summary: CoverageMetrics,
}

#[derive(Deserialize, Serialize)]
struct CoverageMetrics {
    lines: Metric,
    functions: Metric,
    regions: Metric,
}

#[derive(Deserialize, Serialize)]
struct Metric {
    count: u64,
    covered: u64,
}

impl CoverageMetrics {
    fn valid(&self) -> bool {
        [&self.lines, &self.functions, &self.regions]
            .into_iter()
            .all(|metric| metric.covered <= metric.count)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Coverage {
    totals: CoverageMetrics,
    total_files: usize,
    files: Vec<FileCoverage>,
}

#[derive(Serialize)]
struct FileCoverage {
    path: String,
    metrics: CoverageMetrics,
}

fn coverage(bytes: &[u8]) -> Option<Coverage> {
    let mut export: Llvm = serde_json::from_slice(bytes).ok()?;
    if export.format != "llvm.coverage.json.export" || export.data.len() != 1 {
        return None;
    }
    let unit = export.data.pop()?;
    if !unit.totals.valid() || unit.files.iter().any(|file| !file.summary.valid()) {
        return None;
    }
    let total_files = unit.files.len();
    let mut files: Vec<_> = unit
        .files
        .into_iter()
        .map(|file| {
            let path = file
                .filename
                .split_once("/source/")
                .map_or(file.filename.as_str(), |(_, relative)| relative);
            FileCoverage {
                path: short(path),
                metrics: file.summary,
            }
        })
        .collect();
    files.sort_unstable_by(|a, b| {
        let ratio = |file: &FileCoverage| {
            let lines = &file.metrics.lines;
            if lines.count == 0 {
                2.0
            } else {
                lines.covered as f64 / lines.count as f64
            }
        };
        ratio(a).total_cmp(&ratio(b)).then_with(|| a.path.cmp(&b.path))
    });
    files.truncate(MAX_ROWS);
    Some(Coverage {
        totals: unit.totals,
        total_files,
        files,
    })
}

#[derive(Default, Serialize)]
struct TestCounts {
    passed: u64,
    failed: u64,
    skipped: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tests {
    counts: TestCounts,
    total_suites: usize,
    suites: Vec<Suite>,
    failures: Vec<FailedTest>,
}

#[derive(Serialize)]
struct Suite {
    name: String,
    counts: TestCounts,
}

#[derive(Serialize)]
struct FailedTest {
    suite: String,
    name: String,
}

fn tests(bytes: &[u8]) -> Option<Tests> {
    let options = roxmltree::ParsingOptions {
        nodes_limit: 250_000,
        ..Default::default()
    };
    let xml = roxmltree::Document::parse_with_options(std::str::from_utf8(bytes).ok()?, options).ok()?;
    if !matches!(xml.root_element().tag_name().name(), "testsuite" | "testsuites") {
        return None;
    }
    let mut report = Tests {
        counts: TestCounts::default(),
        suites: vec![],
        failures: vec![],
        total_suites: 0,
    };
    for suite in xml.descendants().filter(|node| node.has_tag_name("testsuite")) {
        report.total_suites += 1;
        let name = short(suite.attribute("name").unwrap_or("Unnamed suite"));
        let mut counts = TestCounts::default();
        for case in suite.children().filter(|node| node.has_tag_name("testcase")) {
            if case
                .children()
                .any(|child| child.has_tag_name("failure") || child.has_tag_name("error"))
            {
                counts.failed += 1;
                if report.failures.len() < MAX_ROWS {
                    report.failures.push(FailedTest {
                        suite: name.clone(),
                        name: short(case.attribute("name").unwrap_or("Unnamed test")),
                    });
                }
            } else if case.children().any(|child| child.has_tag_name("skipped")) {
                counts.skipped += 1;
            } else {
                counts.passed += 1;
            }
        }
        report.counts.passed += counts.passed;
        report.counts.failed += counts.failed;
        report.counts.skipped += counts.skipped;
        if report.suites.len() < MAX_ROWS {
            report.suites.push(Suite { name, counts });
        }
    }
    Some(report)
}

fn doctests(bytes: &[u8]) -> Option<TestCounts> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut counts = TestCounts::default();
    let mut found = false;
    for line in text.lines().filter_map(|line| line.strip_prefix("test result: ")) {
        let (_, rest) = line.split_once(". ")?;
        let mut fields = rest.split("; ");
        let parse = |field: Option<&str>, suffix| -> Option<u64> { field?.strip_suffix(suffix)?.parse().ok() };
        counts.passed = counts.passed.checked_add(parse(fields.next(), " passed")?)?;
        counts.failed = counts.failed.checked_add(parse(fields.next(), " failed")?)?;
        counts.skipped = counts.skipped.checked_add(parse(fields.next(), " ignored")?)?;
        found = true;
    }
    found.then_some(counts)
}
