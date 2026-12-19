import argparse
import datetime
import json
import os
import re
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def read_manifest():
    path = ROOT / "Cargo.toml"
    text = path.read_text(encoding="utf-8")
    version_match = re.search(r'^version = "([^"]+)"', text, re.MULTILINE)
    version = version_match.group(1) if version_match else ""
    license_match = re.search(r'^license = "([^"]+)"', text, re.MULTILINE)
    license_id = license_match.group(1) if license_match else "MIT"
    dependencies = []
    section = ""
    for raw in text.splitlines():
        line = raw.strip()
        if line.startswith("[") and line.endswith("]"):
            section = line[1:-1].strip()
            continue
        if section == "dependencies" and "=" in line and not line.startswith("["):
            name = line.split("=", 1)[0].strip()
            value = line.split("=", 1)[1].strip()
            version_match = re.search(r'"([^"]+)"', value)
            dependencies.append({
                "type": "library",
                "name": name,
                "version": version_match.group(1) if version_match else value,
            })
    return version, license_id, dependencies


def timestamp():
    epoch = os.environ.get("SOURCE_DATE_EPOCH")
    if epoch and epoch.isdigit():
        moment = datetime.datetime.fromtimestamp(int(epoch), tz=datetime.timezone.utc)
    else:
        moment = datetime.datetime.now(tz=datetime.timezone.utc)
    return moment.replace(microsecond=0).isoformat().replace("+00:00", "Z")


def main():
    parser = argparse.ArgumentParser(description="Generate the Turtly CycloneDX SBOM.")
    parser.add_argument("--version", default="")
    parser.add_argument("--extension", default="")
    parser.add_argument("--commit", default="")
    parser.add_argument("--toolchain", default="")
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    manifest_version, license_id, dependencies = read_manifest()
    version = args.version or manifest_version
    identity = f"{version}:{args.commit}:{args.extension}"
    serial = "urn:uuid:" + str(uuid.uuid5(uuid.NAMESPACE_URL, "https://github.com/ennouhiadam/Turtly/releases/sbom/" + identity))
    properties = [
        {"name": "source_repository", "value": "https://github.com/ennouhiadam/Turtly"},
        {"name": "source_commit", "value": args.commit or "unknown"},
        {"name": "extension_version", "value": args.extension or "unknown"},
        {"name": "rust_toolchain", "value": args.toolchain or "unknown"},
        {"name": "published_binaries", "value": "turtly,turtly-lsp,turtly-dap"},
        {"name": "release_profile", "value": "opt-level=3,lto=fat,codegen-units=1,panic=abort,strip=true"},
    ]
    document = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "serialNumber": serial,
        "version": 1,
        "metadata": {
            "timestamp": timestamp(),
            "tools": [
                {
                    "vendor": "Turtly",
                    "name": "tools/sbom.py",
                    "version": "1",
                }
            ],
            "component": {
                "type": "application",
                "bom-ref": f"pkg:cargo/turtly@{version}",
                "name": "turtly",
                "version": version,
                "description": "Turtly language compiler, bytecode VM, CLI, and packaging tools",
                "licenses": [{"license": {"id": license_id}}],
                "purl": f"pkg:cargo/turtly@{version}",
                "properties": properties,
            },
        },
        "components": dependencies,
    }
    output = Path(args.out)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"Wrote {output} with {len(dependencies)} components.")


if __name__ == "__main__":
    main()
