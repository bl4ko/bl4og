FROM --platform=$BUILDPLATFORM ghcr.io/rust-cross/cargo-zigbuild:0.23.4@sha256:d8313491ec5798de0633fdc1c5753761bff79967bea69076020dc78121b2cca8 AS tools
RUN cargo install cargo-auditable --locked --version 0.7.7 --root /tools

FROM --platform=$BUILDPLATFORM ghcr.io/rust-cross/cargo-zigbuild:0.23.4@sha256:d8313491ec5798de0633fdc1c5753761bff79967bea69076020dc78121b2cca8 AS build
ARG TARGETARCH
COPY --from=tools /tools/bin/cargo-auditable /usr/local/cargo/bin/cargo-auditable
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,id=bl4og-target-${TARGETARCH} \
    case "$TARGETARCH" in \
      amd64) triple=x86_64-unknown-linux-musl ;; \
      arm64) triple=aarch64-unknown-linux-musl ;; \
      *) echo "unsupported TARGETARCH $TARGETARCH" >&2; exit 1 ;; \
    esac && \
    rustup target add "$triple" && \
    cargo auditable zigbuild --release --locked --target "$triple" && \
    install -D "target/$triple/release/bl4og" /out/bl4og

FROM scratch
LABEL org.opencontainers.image.title="bl4og" \
      org.opencontainers.image.description="Minimal Rust and clanker-ui blog engine for blog.bl4ko.com" \
      org.opencontainers.image.source="https://github.com/bl4ko/bl4og"
COPY --from=build /out/bl4og /bl4og
COPY ui /ui
COPY posts /posts
ENV PORT=8080 POSTS_DIR=/posts UI_DIR=/ui
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/bl4og"]
