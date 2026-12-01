#!/usr/bin/env python3
"""Download a real CC0 PBR ground texture from ambientCG into assets/textures/.

Run this on a device WITH internet (e.g. Termux), then commit the result:

    python3 scripts/fetch_assets.py                # default query: "gravel ground"
    python3 scripts/fetch_assets.py "dirt ground"  # pick another search
    python3 scripts/fetch_assets.py --id Ground037 # or an exact ambientCG id

It asks the official ambientCG API (https://docs.ambientcg.com/api/v2/full_json/)
for the download link, so no URL is hard-coded, saves the Color (albedo) map as
assets/textures/terrain_albedo.png, and appends source/license info to
ASSET_LICENSES.md. All ambientCG assets are CC0 (https://docs.ambientcg.com/license/).
"""
import io
import json
import sys
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
API = "https://ambientcg.com/api/v2/full_json"
HEADERS = {"User-Agent": "RustSurvival-asset-fetch/1.0"}


def get(url):
    req = urllib.request.Request(url, headers=HEADERS)
    with urllib.request.urlopen(req, timeout=120) as r:
        return r.read()


def find_downloads(node, out):
    """Collect every {attribute, fullDownloadPath} pair, whatever the nesting."""
    if isinstance(node, dict):
        if "attribute" in node and "fullDownloadPath" in node:
            out.append((node["attribute"], node["fullDownloadPath"]))
        for v in node.values():
            find_downloads(v, out)
    elif isinstance(node, list):
        for v in node:
            find_downloads(v, out)
    return out


def pick_asset(args):
    params = {"type": "Material", "limit": "5", "include": "downloadData"}
    if args[:1] == ["--id"] and len(args) > 1:
        params["id"] = args[1]
    else:
        params["q"] = " ".join(args) or "gravel ground"
        params["sort"] = "Popular"
    data = json.loads(get(API + "?" + urllib.parse.urlencode(params)))
    for asset in data.get("foundAssets", []):
        downloads = find_downloads(asset, [])
        for attribute, url in downloads:
            if attribute.upper() == "1K-PNG":
                return asset["assetId"], url
    sys.exit("No matching 1K-PNG material found; try another search.")


def main():
    asset_id, url = pick_asset(sys.argv[1:])
    print(f"Downloading {asset_id} ({url}) ...")
    archive = zipfile.ZipFile(io.BytesIO(get(url)))
    color = [n for n in archive.namelist() if n.lower().endswith("_color.png")]
    if not color:
        sys.exit("Archive has no *_Color.png; names: " + ", ".join(archive.namelist()))
    dest = ROOT / "assets" / "textures" / "terrain_albedo.png"
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(archive.read(color[0]))
    print(f"Wrote {dest} ({dest.stat().st_size // 1024} KiB)")

    lic = ROOT / "ASSET_LICENSES.md"
    with lic.open("a", encoding="utf-8") as f:
        f.write(
            f"\n## assets/textures/terrain_albedo.png\n"
            f"- Source: https://ambientcg.com/a/{asset_id}\n"
            f"- Author: ambientCG (Lennart Demes)\n"
            f"- License: CC0 1.0 (https://docs.ambientcg.com/license/)\n"
            f"- Fetched with scripts/fetch_assets.py (file: {color[0]})\n"
        )
    print("Appended license info to ASSET_LICENSES.md. Now rebuild the game.")


if __name__ == "__main__":
    main()
