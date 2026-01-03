#!/bin/bash
# Flatpak build helper script for Yam

set -e

cd "$(dirname "$0")/.."

case "${1:-build}" in
    build)
        flatpak-builder --user --force-clean build-dir dev.myyc.yam.json
        ;;
    install)
        flatpak-builder --user --force-clean build-dir dev.myyc.yam.json
        flatpak-builder --user --install build-dir dev.myyc.yam.json
        ;;
    bundle)
        flatpak-builder --user --force-clean --repo=repo build-dir dev.myyc.yam.json
        flatpak build-bundle repo yam.flatpak dev.myyc.yam
        echo "Created yam.flatpak"
        ;;
    clean)
        rm -rf build-dir repo .flatpak-builder
        ;;
    *)
        echo "Usage: $0 {build|install|bundle|clean}"
        ;;
esac
