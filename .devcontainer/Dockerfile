FROM mcr.microsoft.com/devcontainers/base:ubuntu26.04

ARG ATFE=23.1.0
ARG RENODE=1.17.0

COPY --from=ghcr.io/astral-sh/uv:latest /uv /uvx /usr/local/bin/

RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential doom-wad-shareware gcc-multilib jq libicu78 libudev1 xz-utils \
    && rm -rf /var/lib/apt/lists/*

RUN curl -sSL "https://github.com/arm/arm-toolchain/releases/download/release-$ATFE-ATfE/ATfE-$ATFE-Linux-x86_64.tar.xz" \
    | tar -xJ -C /opt
ENV PATH="/opt/ATfE-$ATFE-Linux-x86_64/bin:$PATH"

RUN mkdir /opt/renode \
    && curl -sSL "https://github.com/renode/renode/releases/download/v$RENODE/renode-$RENODE.linux-portable.tar.gz" \
    | tar -xz -C /opt/renode --strip-components=1 \
    && UV_PYTHON_INSTALL_DIR=/opt/python uv venv --python 3.12 /opt/renode/venv \
    && uv pip install --no-cache --python /opt/renode/venv -r /opt/renode/tests/requirements.txt
ENV PATH="/opt/renode:/opt/renode/venv/bin:$PATH"

USER vscode
ENV PATH="/home/vscode/.cargo/bin:$PATH"
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal \
        --target thumbv6m-none-eabi,i686-unknown-linux-gnu --component rustfmt,clippy \
    && cargo install flip-link --locked \
    && uv python install \
    && curl -sSLf https://github.com/probe-rs/probe-rs/releases/latest/download/probe-rs-tools-installer.sh | sh \
    && rm -rf ~/.cargo/registry
