"""Copy package notices for the selected ARM64 runtime graph."""
import json
from pathlib import Path
import shutil
import sys

metadata = json.loads(Path(sys.argv[1]).read_text())
graph = Path(sys.argv[2]).read_text().splitlines()
destination = Path(sys.argv[3])
destination.mkdir(parents=True, exist_ok=True)
selected = {tuple(line.split()[:2]) for line in graph if line.strip()}
known = {(p["name"], f"v{p['version']}") for p in metadata["packages"]}
missing = selected - known
if missing:
    sys.exit("Missing package metadata for " + ", ".join(" ".join(p) for p in sorted(missing)))
index = []

for package in sorted(metadata["packages"], key=lambda pkg: (pkg["name"], pkg["version"])):
    name, version = package["name"], package["version"]
    if package["source"] is None or (name, f"v{version}") not in selected:
        continue
    source = Path(package["manifest_path"]).parent
    target = destination / f"{name}-{version}"
    target.mkdir(exist_ok=True)
    notices = [
        path for path in source.iterdir() if path.is_file()
        and path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"))
    ]
    if package["license_file"]:
        notices.append(source / package["license_file"])
    for notice in notices:
        shutil.copy2(notice, target / notice.name)
    licenses = source / "LICENSES"
    if licenses.is_dir():
        for license_file in licenses.iterdir():
            if license_file.is_file() and not license_file.name.startswith("LicenseRef-Slint"):
                shutil.copy2(license_file, target / license_file.name)
    if not any(target.iterdir()):
        vcs = source / ".cargo_vcs_info.json"
        if vcs.is_file():
            commit = json.loads(vcs.read_text())["git"]["sha1"]
            extra = Path(__file__).resolve().parents[1] / "packaging" / "crate-notices" / commit
            for notice in sorted(extra.glob("LICENSE*")):
                shutil.copy2(notice, target / notice.name)
        if not any(target.iterdir()):
            sys.exit(f"Missing license text for {name} {version}. Review its pinned source notices.")
    index.append(f"{name} v{version}\t{package['license']}\t{package['source']}")

(destination / "crate-licenses.tsv").write_text(
    "Package\tDeclared license\tSource\n" + "\n".join(index) + "\n"
)
