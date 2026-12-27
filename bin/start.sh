#!/usr/bin/env bash
# Starts one image, by its fingerprint, in one environment. Needs Podman.
# Usage: IMAGE=ghcr.io/you/app bin/start.sh ENVIRONMENT PORT DIGEST
set -euo pipefail
environment=$1 port=$2 digest=$3
podman run --detach --replace --name "app-$environment" \
    --publish "127.0.0.1:$port:8080" \
    --read-only --cap-drop=all --security-opt=no-new-privileges --memory=128m \
    "${IMAGE:?"say which image, without the tag"}@$digest"
