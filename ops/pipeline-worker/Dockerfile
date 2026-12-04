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
COPY --from=scanner /usr/local/bin/trivy /usr/local/bin/trivy
RUN test -n "$NEXTEST_VERSION" && test -n "$LLVM_COV_VERSION" \
    && rustup component add rustfmt clippy llvm-tools-preview \
    && cargo install --locked --root /usr/local --version "=$NEXTEST_VERSION" cargo-nextest \
    && cargo install --locked --root /usr/local --version "=$LLVM_COV_VERSION" cargo-llvm-cov \
    && mkdir -p /opt/trivy /opt/npm-cache \
    && trivy --cache-dir /opt/trivy image --download-db-only

FROM tools AS warmed
WORKDIR /preload
COPY . /preload
RUN test -f Cargo.lock && cargo fetch --locked \
    && if [ -f package.json ]; then npm ci --ignore-scripts --no-audit --no-fund --cache /opt/npm-cache; fi

FROM tools AS worker
COPY --from=warmed /opt/cargo/ /opt/cargo/
COPY --from=warmed /opt/npm-cache/ /opt/npm-cache/
RUN chmod -R a+rwX /opt/cargo /opt/npm-cache /opt/trivy
