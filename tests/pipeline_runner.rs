#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn invoke(directory: &Path, program: &str, args: &[&str]) {
    let output = Command::new(program)
        .current_dir(directory)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{program} {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn tool(path: &Path, script: &str) {
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn runner_invokes_required_stages_and_packages_both_template_types() {
    let work = std::env::temp_dir().join(laravel::str::uuid7().to_string());
    let source = work.join("source");
    let tools = work.join("tools");
    fs::create_dir_all(source.join("public")).unwrap();
    fs::create_dir(&tools).unwrap();
    fs::write(source.join("Cargo.lock"), "").unwrap();
    fs::write(source.join("package.json"), "{}").unwrap();
    fs::write(source.join("public/index.html"), "<h1>fixture</h1>").unwrap();
    invoke(&work, "tar", &["-cf", "source.tar", "-C", "source", "."]);

    let prefix = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap());
    tool(
        &tools.join("trivy"),
        r#"#!/bin/sh
set -eu
test "$1 $2 $3" = '--config /dev/null fs'
while [ "$#" -gt 0 ]; do
    case "$1" in
        +) exit 2 ;;
        --output) printf '{"report":"fixture"}\n' > "$2"; exit 0 ;;
    esac
    shift
done
exit 2
"#,
    );
    tool(
        &tools.join("cargo"),
        r#"#!/bin/sh
set -eu
case "$1" in
    fmt|clippy) exit 0 ;;
    test) printf 'doctests passed\n' ;;
    nextest) printf '<testsuites />\n' > "$FIXTURE_OUT/tests.xml" ;;
    llvm-cov) printf '{"coverage":"fixture"}\n' > "$FIXTURE_OUT/coverage.json" ;;
    metadata) printf '{"packages":[{"manifest_path":"%s/Cargo.toml","targets":[{"kind":["bin"],"name":"sample"}]}]}\n' "$PWD" ;;
    build)
        while [ "$#" -gt 1 ] && [ "$1" != --target ]; do
            shift
        done
        test "$1" = --target
        printf '%s\n' "$2" > "$PWD/sample"
        printf '{"reason":"compiler-artifact","target":{"name":"sample","kind":["bin"]},"executable":"%s/sample"}\n' "$PWD"
        ;;
    package)
        mkdir -p "$CARGO_TARGET_DIR/package"
        printf 'fixture crate' > "$CARGO_TARGET_DIR/package/sample.crate"
        ;;
    *) exit 2 ;;
esac
"#,
    );
    tool(
        &tools.join("npm"),
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FIXTURE_OUT/frontend.log\"\n",
    );
    for kind in ["laravel_rust_app", "laravel_rust_library"] {
        let out = work.join(kind);
        fs::create_dir(&out).unwrap();
        let script = include_str!("../src/support/pipelines/runner.sh")
            .replace("/pipeline-source.tar", work.join("source.tar").to_str().unwrap())
            .replace("/out/", &format!("{}/", out.display()));
        let entry = work.join("runner.sh");
        fs::write(&entry, script).unwrap();
        let output = Command::new("sh")
            .args([entry.as_os_str(), kind.as_ref()])
            .env("PATH", &prefix)
            .env("FIXTURE_OUT", &out)
            .env("TMPDIR", &work)
            .current_dir(&work)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
        for (_, file) in app::support::pipelines::registry::required_outputs(kind) {
            assert!(out.join(file).is_file(), "{kind} did not create {file}");
        }
        if kind == "laravel_rust_app" {
            for (file, target) in [
                ("app-linux-arm64.tar.gz", "aarch64-unknown-linux-gnu"),
                ("app-linux-amd64.tar.gz", "x86_64-unknown-linux-gnu"),
            ] {
                let listing = Command::new("tar")
                    .current_dir(&out)
                    .args(["-tzf", file])
                    .output()
                    .unwrap();
                assert!(listing.status.success());
                let files = String::from_utf8(listing.stdout).unwrap();
                assert!(files.contains("./bin/app"));
                assert!(files.contains("./public/index.html"));
                let bin = Command::new("tar")
                    .current_dir(&out)
                    .args(["-xOzf", file, "./bin/app"])
                    .output()
                    .unwrap();
                assert!(bin.status.success());
                assert_eq!(String::from_utf8(bin.stdout).unwrap().trim(), target);
            }
            assert!(
                fs::read_to_string(out.join("frontend.log"))
                    .unwrap()
                    .contains("run build")
            );
        } else {
            assert_eq!(fs::read(out.join("artifact")).unwrap(), b"fixture crate");
            assert!(!out.join("frontend.log").exists());
        }
    }
    fs::remove_dir_all(work).unwrap();
}
