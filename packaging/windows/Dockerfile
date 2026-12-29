FROM debian:trixie-slim
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    wixl msitools 7zip zip curl ca-certificates && rm -rf /var/lib/apt/lists/*
