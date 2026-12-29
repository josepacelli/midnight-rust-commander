FROM debian:trixie-slim
RUN --mount=type=tmpfs,target=/var/cache/apt/archives --mount=type=tmpfs,target=/var/lib/apt/lists \
    apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends wixl msitools zip
