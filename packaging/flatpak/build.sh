#!/bin/sh
# Build the Flatpak from this checkout, install it for the current user, and
# write a single-file bundle to target/flatpak/alekhyam.flatpak.
#
# Needs: flatpak, the org.flatpak.Builder app, and (installed on first run
# from Flathub) org.gnome.Sdk//51 with the rust-stable extension.
set -eu
cd "$(dirname "$0")/../.."
id=io.github.ven7527.alekhyam
manifest=packaging/flatpak/$id.yml

python3 packaging/flatpak/generateCargoSources.py
flatpak run org.flatpak.Builder --user --install --install-deps-from=flathub \
    --force-clean --disable-rofiles-fuse --repo=target/flatpak/repo \
    target/flatpak/build "$manifest"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    target/flatpak/repo target/flatpak/alekhyam.flatpak "$id"
echo "Installed $id; bundle at target/flatpak/alekhyam.flatpak"
