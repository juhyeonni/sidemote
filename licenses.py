"""Prints the notices of this app and of every crate compiled into it."""
import json
import subprocess
from pathlib import Path

root = Path(__file__).parent
command = ["cargo", "metadata", "--format-version", "1", "--locked"]
for target in ("aarch64-apple-darwin", "x86_64-apple-darwin"):
    command += ["--filter-platform", target]
data = json.loads(subprocess.check_output(command, cwd=root))
packages = {p["id"]: p for p in data["packages"]}
nodes = {n["id"]: n for n in data["resolve"]["nodes"]}

linked, waiting = set(), [data["resolve"]["root"]]
while waiting:
    current = waiting.pop()
    if current in linked:
        continue
    linked.add(current)
    for dep in nodes[current]["deps"]:
        proc_macro = any("proc-macro" in t["kind"] for t in packages[dep["pkg"]]["targets"])
        if not proc_macro and any(k["kind"] is None for k in dep["dep_kinds"]):
            waiting.append(dep["pkg"])

print((root / "LICENSE").read_text())
print((root / "THIRD_PARTY_NOTICES.md").read_text())
print("# Rust crates\n")
texts = {}
for package in sorted((packages[i] for i in linked if i != data["resolve"]["root"]), key=lambda p: p["name"]):
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")))
    print(f"- {package['name']} {package['version']}: {package['license']}" + ("" if files else f" (no text in the crate, see {package['repository']})"))
    for file in files:
        texts.setdefault(file.read_text(errors="replace").strip(), []).append(package["name"])
for text, names in texts.items():
    print(f"\n---\n\n{', '.join(dict.fromkeys(names))}\n\n{text}")
