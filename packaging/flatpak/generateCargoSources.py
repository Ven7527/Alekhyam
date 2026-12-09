#!/usr/bin/env python3
"""Turn Cargo.lock into flatpak-builder sources for an offline build.

Flatpak builds have no network, so every crate is listed as an archive
source (checked against the hash in Cargo.lock) and unpacked into a vendor
directory that cargo is pointed at. Run it again whenever Cargo.lock
changes:

    python3 packaging/flatpak/generateCargoSources.py
"""
import json
import sys
import tomllib
from pathlib import Path

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
root = Path(__file__).resolve().parents[2]
lockPath = root / "Cargo.lock"
outPath = Path(__file__).with_name("cargo-sources.json")


def main():
    lock = tomllib.loads(lockPath.read_text())
    sources = []
    skipped = []
    for pkg in lock["package"]:
        source = pkg.get("source")
        if source is None:
            continue  # our own workspace crates
        if source != CRATES_IO or "checksum" not in pkg:
            skipped.append(f"{pkg['name']} {pkg['version']} ({source})")
            continue
        name, version, checksum = pkg["name"], pkg["version"], pkg["checksum"]
        dest = f"cargo/vendor/{name}-{version}"
        sources.append({
            "type": "archive",
            "archive-type": "tar-gzip",
            "url": f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
            "sha256": checksum,
            "dest": dest,
        })
        # Cargo insists on a checksum file in every vendored crate.
        sources.append({
            "type": "inline",
            "contents": json.dumps({"package": checksum, "files": {}}),
            "dest": dest,
            "dest-filename": ".cargo-checksum.json",
        })
    sources.append({
        "type": "inline",
        "contents": "[source.vendored-sources]\ndirectory = \"cargo/vendor\"\n\n"
                    "[source.crates-io]\nreplace-with = \"vendored-sources\"\n",
        "dest": "cargo",
        "dest-filename": "config.toml",
    })
    if skipped:
        sys.exit("Only crates.io dependencies can be vendored; found:\n  " + "\n  ".join(skipped))
    outPath.write_text(json.dumps(sources, indent=2) + "\n")
    print(f"Wrote {len(sources) // 2} crates to {outPath.relative_to(root)}")


if __name__ == "__main__":
    main()
