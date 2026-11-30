"""Install pinned official static cargo-semver-checks, verifying SHA-256 first."""
import hashlib
import io
from pathlib import Path
import platform
import sys
import tarfile
import urllib.request

VERSION = "0.51.0"
ASSETS = {
    "x86_64": ("x86_64-unknown-linux-musl", "396c8508d973c83de52660943a057e971b586f7511c3ba695762373452b43d5b"),
    "aarch64": ("aarch64-unknown-linux-musl", "a7355f6d36edab9f76ea3fe565b9f5727394ca64f6ad751b8be24ac65a902136"),
}


def main(root):
    target, digest = ASSETS[platform.machine()]
    name = f"cargo-semver-checks-{target}.tar.gz"
    url = f"https://github.com/obi1kenobi/cargo-semver-checks/releases/download/v{VERSION}/{name}"
    with urllib.request.urlopen(url, timeout=60) as response:
        raw = response.read(64 * 1024 * 1024 + 1)
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError("Pinned cargo-semver-checks archive checksum mismatch")
    root.mkdir(parents=True, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
        member, = [m for m in archive.getmembers()
                   if m.isfile() and Path(m.name).name == "cargo-semver-checks"]
        binary = root / "cargo-semver-checks"
        binary.write_bytes(archive.extractfile(member).read())
        binary.chmod(0o755)
    print(f"Verified cargo-semver-checks {VERSION}: {digest}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
