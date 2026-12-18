#!/usr/bin/env python3
"""Collect upstream license and notice files for the linked workspace packages."""

import json
from pathlib import Path
import subprocess
import sys

metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", sys.argv[1]]
))
packages = {package["id"]: package for package in metadata["packages"]}
nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
pending = list(metadata["workspace_members"])
visited = set()
while pending:
    entry = pending.pop()
    if entry in visited:
        continue
    visited.add(entry)
    pending.extend(
        dep["pkg"] for dep in nodes[entry]["deps"]
        if any(kind["kind"] != "dev" for kind in dep["dep_kinds"])
    )

printed = set()
for entry in sorted(visited, key=lambda entry: (packages[entry]["name"], entry)):
    package = packages[entry]
    if package["source"] is None:
        continue
    root = Path(package["manifest_path"]).parent
    files = set()
    if package["license_file"]:
        files.add(root / package["license_file"])
    if package["name"] == "libcosmic":
        files.update(root.glob("res/*/LICENSE*"))
        files.update(root.glob("cosmic-icons/LICENSE*"))
    if package["name"] == "iced_core":
        files.update(root.glob("src/layout/*LICENSE*"))
    for ancestor in (root, *root.parents):
        for path in ancestor.iterdir():
            if path.is_file() and path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")):
                files.add(path)
        if (ancestor / ".git").exists() or (ancestor / ".cargo-checksum.json").exists() or (ancestor / ".cargo-ok").exists():
            break
        if ancestor != root and not ancestor.is_relative_to(root.parents[2]):
            break
    print(f'{package["name"]} {package["version"]}')
    print(package["license"] or "See upstream license text", package["source"])
    for path in sorted(files):
        try:
            contents = path.read_text(errors="replace").strip()
        except OSError:
            continue
        if contents in printed:
            print(f"{path.name} appears above.")
        else:
            print(f"\n{path.name}\n{contents}")
            printed.add(contents)
    print()
