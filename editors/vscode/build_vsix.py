import argparse
import json
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parent

CONTENT_TYPES = """<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension=".json" ContentType="application/json" />
  <Default Extension=".js" ContentType="application/javascript" />
  <Default Extension=".md" ContentType="text/markdown" />
  <Default Extension=".png" ContentType="image/png" />
  <Default Extension=".txt" ContentType="text/plain" />
  <Default Extension=".vsixmanifest" ContentType="text/xml" />
</Types>
"""

FILES = [
    "package.json",
    "extension.js",
    "lsp.js",
    "language.js",
    "language-configuration.json",
    "syntaxes/turtly.tmLanguage.json",
    "snippets/turtly.json",
    "fileicons/turtly-icon-theme.json",
    "fileicons/file-icon.png",
    "assets/icon.png",
    "assets/file-icon.png",
    ("readme.md", "README.md"),
    ("changelog.md", "CHANGELOG.md"),
    "LICENSE",
]


def manifest(package):
    description = escape(package["description"])
    display_name = escape(package["displayName"])
    tags = escape(",".join(package.get("keywords", [])))
    categories = escape(",".join(package.get("categories", [])))
    engine = escape(package["engines"]["vscode"])
    publisher = escape(package["publisher"])
    name = escape(package["name"])
    version = escape(package["version"])
    icon = escape(package["icon"])
    return f"""<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="en-US" Id="{name}" Version="{version}" Publisher="{publisher}" />
    <DisplayName>{display_name}</DisplayName>
    <Description xml:space="preserve">{description}</Description>
    <Tags>{tags}</Tags>
    <Categories>{categories}</Categories>
    <GalleryFlags>Public</GalleryFlags>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="{engine}" />
      <Property Id="Microsoft.VisualStudio.Code.ExtensionDependencies" Value="" />
      <Property Id="Microsoft.VisualStudio.Code.ExtensionPack" Value="" />
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace" />
      <Property Id="Microsoft.VisualStudio.Code.LocalizedLanguages" Value="" />
    </Properties>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code" />
  </Installation>
  <Dependencies />
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true" />
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true" />
    <Asset Type="Microsoft.VisualStudio.Services.Content.Changelog" Path="extension/CHANGELOG.md" Addressable="true" />
    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE" Addressable="true" />
    <Asset Type="Microsoft.VisualStudio.Services.Icons.Default" Path="extension/{icon}" Addressable="true" />
  </Assets>
</PackageManifest>
"""


def build(output):
    package = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
    icon = package.get("icon")
    if (
        not isinstance(icon, str)
        or icon.startswith("./")
        or icon.startswith("../")
        or icon.startswith("/")
        or "\\" in icon
    ):
        raise SystemExit("package.json icon must be a normalized relative path")
    output.parent.mkdir(parents=True, exist_ok=True)
    def write_entry(archive, name, data):
        info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        info.external_attr = 0o644 << 16
        archive.writestr(info, data)

    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
        write_entry(archive, "[Content_Types].xml", CONTENT_TYPES.encode("utf-8"))
        write_entry(archive, "extension.vsixmanifest", manifest(package).encode("utf-8"))
        for entry in FILES:
            if isinstance(entry, tuple):
                relative, archive_name = entry
            else:
                relative = archive_name = entry
            source = ROOT / relative
            if not source.is_file():
                raise SystemExit(f"missing extension file: {relative}")
            write_entry(archive, "extension/" + archive_name, source.read_bytes())
    with zipfile.ZipFile(output) as archive:
        names = set(archive.namelist())
        required = {
            "[Content_Types].xml",
            "extension.vsixmanifest",
            "extension/package.json",
            "extension/extension.js",
            "extension/lsp.js",
            "extension/language.js",
            "extension/syntaxes/turtly.tmLanguage.json",
            "extension/snippets/turtly.json",
            "extension/fileicons/turtly-icon-theme.json",
            "extension/fileicons/file-icon.png",
            "extension/assets/icon.png",
            "extension/assets/file-icon.png",
            "extension/README.md",
            "extension/CHANGELOG.md",
            "extension/LICENSE",
        }
        missing = sorted(required - names)
        if missing:
            raise SystemExit("incomplete VSIX: " + ", ".join(missing))
        manifest_root = ET.fromstring(archive.read("extension.vsixmanifest"))
        namespace = {"vsix": "http://schemas.microsoft.com/developer/vsx-schema/2011"}
        assets = {
            asset.attrib["Type"]: asset.attrib["Path"]
            for asset in manifest_root.findall("vsix:Assets/vsix:Asset", namespace)
        }
        for asset_path in assets.values():
            if asset_path not in names:
                raise SystemExit(f"manifest asset is missing from VSIX: {asset_path}")
        if assets.get("Microsoft.VisualStudio.Services.Icons.Default") != "extension/" + icon:
            raise SystemExit("manifest icon does not match package.json")
    print(f"Wrote {output} with {len(FILES) + 2} entries.")


def main():
    package = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
    parser = argparse.ArgumentParser(description="Build the Turtly VSIX package.")
    parser.add_argument(
        "--out",
        default=str(ROOT / "dist" / f"turtly-{package['version']}.vsix"),
        help="output VSIX path",
    )
    args = parser.parse_args()
    build(Path(args.out))


if __name__ == "__main__":
    main()
