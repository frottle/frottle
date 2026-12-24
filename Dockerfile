# SPDX-License-Identifier: AGPL-3.0-or-later
# Frottle on Debian 13 (trixie) with base packages.
#
# Build:  podman build -t localhost/frottle:debian13 .
# Run:    podman run --rm localhost/frottle:debian13 examples/smoke.fr
# Or use scripts/podman.sh, which wraps both commands.
FROM debian:13

LABEL org.opencontainers.image.title="frottle" \
      org.opencontainers.image.description="Frottle toolchain on Debian 13 (trixie)" \
      org.opencontainers.image.source="https://github.com/frottle/frottle" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later"

ARG DEBIAN_FRONTEND=noninteractive

# Base packages plus the shared libraries linked by bootstrap/frottle-seed.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        bash \
        ca-certificates \
        coreutils \
        curl \
        findutils \
        git \
        grep \
        libgcc-s1 \
        libssl3t64 \
        libzstd1 \
        openssl \
        procps \
        sed \
        zlib1g \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /opt/frottle

# Filtered by .dockerignore: toolchain, prelude, examples, scripts.
COPY . .

# The interpreter reads lib/prelude.fr relative to its working directory, so
# the frottle wrapper always runs from /opt/frottle.
RUN chmod +x bootstrap/frottle-seed \
    && printf '%s\n' \
        '#!/bin/sh' \
        'cd /opt/frottle || exit 1' \
        'exec /opt/frottle/bootstrap/frottle-seed run /opt/frottle/selfhost/frottle.fr "$@"' \
        > /usr/local/bin/frottle \
    && chmod +x /usr/local/bin/frottle

ENTRYPOINT ["frottle"]
CMD ["examples/smoke.fr"]
