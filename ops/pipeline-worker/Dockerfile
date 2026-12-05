# Provide digest-pinned images. TOOLCHAIN_IMAGE is a reviewed Rust image with
# CA certificates and jq, plus Node/npm for an application with a frontend.
ARG TOOLCHAIN_IMAGE
ARG TRIVY_IMAGE
FROM ${TRIVY_IMAGE} AS scanner
FROM ${TOOLCHAIN_IMAGE} AS tools
USER root
ARG NEXTEST_VERSION
ARG LLVM_COV_VERSION
ENV CARGO_HOME=/opt/cargo
ARG WITH_LINUX_APP_TARGETS=0
COPY --from=scanner /usr/local/bin/trivy /usr/local/bin/trivy
RUN test -n "$NEXTEST_VERSION" && test -n "$LLVM_COV_VERSION" \
    && rustup component add rustfmt clippy llvm-tools-preview \
    && cargo install --locked --root /usr/local --version "=$NEXTEST_VERSION" cargo-nextest \
    && cargo install --locked --root /usr/local --version "=$LLVM_COV_VERSION" cargo-llvm-cov \
    && mkdir -p /opt/trivy /opt/npm-cache \
    && trivy --cache-dir /opt/trivy image --download-db-only

# App images use Debian-compatible toolchains for both GNU Linux targets.
RUN if [ "$WITH_LINUX_APP_TARGETS" = 1 ]; then \
      set -eu; \
      case "$(dpkg --print-architecture)" in \
        arm64) cross="gcc-x86-64-linux-gnu libc6-dev-amd64-cross" ;; \
        amd64) cross="gcc-aarch64-linux-gnu libc6-dev-arm64-cross" ;; \
        *) exit 1 ;; \
      esac; \
      apt-get update; apt-get install -y --no-install-recommends $cross; \
      rm -rf /var/lib/apt/lists/*; \
      rustup target add aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu; \
    fi

FROM tools AS warmed
WORKDIR /preload
COPY . /preload
RUN test -f Cargo.lock && cargo fetch --locked \
    && if [ -f package.json ]; then npm ci --ignore-scripts --no-audit --no-fund --cache /opt/npm-cache; fi

FROM tools AS worker
COPY --from=warmed /opt/cargo/ /opt/cargo/
COPY --from=warmed /opt/npm-cache/ /opt/npm-cache/
RUN chmod -R a+rwX /opt/cargo /opt/npm-cache /opt/trivy
