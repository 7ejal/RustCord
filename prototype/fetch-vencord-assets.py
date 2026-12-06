"""Fetch exact official assets locally; verify before storing. No code execution."""
import hashlib
import pathlib
import sys
import urllib.request

ASSETS = {
    "Vencord.user.js": (838533868, "8d1fef6de751eb5163875cd307d0a0b40b027177dc4f2160d3167b4d47041757"),
    "browser.css": (838533903, "493573ba1090e92383fb84a459939fbfb8ae0ac39f42a2e0532017a41691502b"),
}
def main():
    dest = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "vencord-assets")
    dest.mkdir(parents=True, exist_ok=True)
    for name, (asset, expected) in ASSETS.items():
        req = urllib.request.Request(
            f"https://api.github.com/repos/Vencord/Vencord/releases/assets/{asset}",
            headers={"Accept": "application/octet-stream", "User-Agent": "RustCord-Local-Prototype"})
        with urllib.request.urlopen(req, timeout=30) as response:
            data = response.read(2_000_001)
        if len(data) > 2_000_000 or hashlib.sha256(data).hexdigest() != expected:
            raise ValueError(f"Asset integrity check failed: {name}")
        path = dest / name
        temp = dest / (name + ".tmp")
        temp.write_bytes(data)
        temp.replace(path)
        print(f"Verified {name}")
if __name__ == "__main__":
    main()
