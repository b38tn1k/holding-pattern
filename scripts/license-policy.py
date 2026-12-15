"""Audit Cargo's selected graph against reviewed GPL-3.0-compatible expressions."""
import sys
from pathlib import Path

# Full expressions are deliberate. Any new expression requires a review even when
# it contains a familiar identifier. For Slint, the project elects GPL-3.0-only.
ALLOWED = {
    "(MIT OR Apache-2.0) AND Unicode-3.0",
    "0BSD OR MIT OR Apache-2.0",
    "Apache-2.0",
    "Apache-2.0 AND MIT",
    "Apache-2.0 OR MIT",
    "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
    "Apache-2.0/MIT",
    "BSD-2-Clause",
    "BSD-2-Clause OR Apache-2.0 OR MIT",
    "BSD-3-Clause",
    "BSD-3-Clause OR Apache-2.0",
    "BSD-3-Clause OR MIT OR Apache-2.0",
    "CC0-1.0 OR Apache-2.0",
    "GPL-3.0-only",
    "GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0",
    "ISC",
    "MIT",
    "MIT / Apache-2.0",
    "MIT AND BSD-3-Clause",
    "MIT OR Apache-2.0",
    "MIT OR Apache-2.0 OR Zlib",
    "MIT OR Zlib OR Apache-2.0",
    "MIT/Apache-2.0",
    "Unicode-3.0",
    "Unlicense OR MIT",
    "Zlib",
    "Zlib OR Apache-2.0 OR MIT",
}

packages = {}
checkout_prefix = f" ({Path.cwd()}/"
for line in sys.stdin:
    if "|" not in line:
        continue
    package, expression = line.rstrip().split("|", 1)
    package = package.replace(checkout_prefix, " (")
    packages[package] = expression.removesuffix(" (*)").strip()

if not packages:
    sys.exit("Cargo produced no dependency graph")

failed = False
print("Package\tDeclared license")
for package, expression in sorted(packages.items()):
    if expression not in ALLOWED:
        print(f"Review required for {package}: {expression or 'missing license'}", file=sys.stderr)
        failed = True
    print(f"{package}\t{expression}")
sys.exit(failed)
