"""Append notices for the crates Cargo actually built, including cached artifacts."""

import json
import sys
import tomllib
from collections import defaultdict
from pathlib import Path


manifests = {
    Path(event["manifest_path"])
    for event in map(json.loads, sys.stdin)
    if event["reason"] == "compiler-artifact"
}
manifests.remove(Path("Cargo.toml").resolve())
notices = defaultdict(list)


def include(path, label):
    notices[path.read_text(encoding="utf-8").strip()].append(label)


print("\nThird-party software and build dependencies\n")
for manifest in sorted(manifests, key=lambda p: p.parent.name):
    root = manifest.parent
    pkg = tomllib.loads(manifest.read_text(encoding="utf-8"))["package"]
    name = pkg["name"]
    label = f"{name} {pkg['version']}"
    license_id = pkg["license"]
    print(f"{label} — {license_id} — {pkg['repository']}")
    files = [p for p in root.iterdir() if p.is_file() and p.name.upper().startswith(
        ("LICENSE", "COPYRIGHT", "COPYING", "NOTICE", "UNLICENSE")
    )]
    # Some workspace crates declare Apache-2.0 but omit the workspace license file.
    if not files:
        if "Apache-2.0" not in license_id:
            sys.exit(f"Missing license text for {label}; review before packaging")
        files.append(Path("/usr/share/common-licenses/Apache-2.0"))
    for path in sorted(files):
        include(path, f"{label}: {path.name}")

    if name == "epaint_default_fonts":
        for file, font in {
            "Hack-Regular.txt": "Hack Regular",
            "emoji-icon-font-mit-license.txt": "Emoji Icon Font",
            "OFL.txt": "Noto Emoji — Copyright 2013 Google Inc. All Rights Reserved.",
            "UFL.txt": "Ubuntu Light — Copyright 2011 Canonical Ltd.",
        }.items():
            include(root / "fonts" / file, font)
    elif name == "tracing-core":
        include(root / "src/spin/LICENSE", f"{label}: spin")
    elif name == "wayland-protocols":
        include(root / "protocols/COPYING", f"{label}: protocol descriptions")
    elif name == "wayland-protocols-plasma":
        # winit uses KDE's blur protocol. Retain its XML and separate terms.
        plasma = root / "plasma-wayland-protocols"
        include(plasma / "src/protocols/blur.xml", f"{label}: KDE blur protocol")
        include(plasma / "COPYING.LIB", f"{label}: KDE protocol license")
    elif name == "khronos_api":
        egl = (root / "api_egl/api/egl.xml").read_text(encoding="utf-8")
        notices[egl.split("<!--", 1)[1].split("-->", 1)[0].strip()].append("EGL registry")
        print("OpenGL registry — Copyright (c) 2013-2018 The Khronos Group Inc.")

for text, labels in notices.items():
    print("\n" + "-" * 72)
    print(*labels, sep="\n")
    print("\n" + text)
