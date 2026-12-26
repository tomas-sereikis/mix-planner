"""The licenses of every library the app is built from, for `bundle.sh` to put into it."""
import json, subprocess
from pathlib import Path

target = ["--filter-platform", "aarch64-apple-darwin"]
data = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", *target], capture_output=True, check=True).stdout)
used = {n["id"] for n in data["resolve"]["nodes"]}
print("Mix Planner is built from these libraries. Their source code is at the addresses given.")
for p in sorted(data["packages"], key=lambda p: p["name"]):
    if p["id"] not in used or p["source"] is None:
        continue
    print(f"\n{'=' * 80}\n{p['name']} {p['version']}  ({p['license'] or 'see below'})\n{p['repository'] or ''}\n")
    folder = Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE")))
    print("\n".join(f.read_text(errors="replace").strip() for f in files) or ", ".join(p["authors"]))
