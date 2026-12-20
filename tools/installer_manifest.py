"""Generate the R2 installer index from the four verified release binaries."""

import argparse
import hashlib
import json
import shutil
from pathlib import Path

INSTALLERS = {
    "aarch64-apple-darwin": "scoopup-aarch64-apple-darwin",
    "x86_64-unknown-linux-gnu": "scoopup-x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu": "scoopup-aarch64-unknown-linux-gnu",
    "x86_64-pc-windows-gnullvm": "scoopup-x86_64-pc-windows-gnullvm.exe",
}


def generate(version, directory):
    lines = ["schema = 1", f"version = {json.dumps(version)}"]
    for host, name in INSTALLERS.items():
        binary = directory / name
        size = binary.stat().st_size
        if not size:
            raise ValueError(f"Installer is empty: {binary}")
        with binary.open("rb") as source:
            sha256 = hashlib.file_digest(source, "sha256").hexdigest()
        # scoop-install 0.5–0.6 validate the exact legacy path. Both
        # downloads must match the same size and SHA-256.
        legacy = name.replace("scoopup-", "scoop-install-", 1)
        shutil.copyfile(binary, directory / legacy)
        lines.extend(
            [
                "",
                f"[installers.{json.dumps(host)}]",
                f"path = {json.dumps(f'{version}/{legacy}')}",
                f"scoopup_path = {json.dumps(f'{version}/{name}')}",
                f"size = {size}",
                f"sha256 = {json.dumps(sha256)}",
            ]
        )
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    (args.directory / "latest.toml").write_text(
        generate(args.version, args.directory), encoding="utf-8"
    )


if __name__ == "__main__":
    main()
