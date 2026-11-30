"""Compiler oracle for the public dependency identity break hidden by semver tooling."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    with tempfile.TemporaryDirectory(prefix="core-types-identity-") as temporary:
        root = Path(temporary)
        (root / "src").mkdir()
        (root / "Cargo.toml").write_text('''[package]
name = "core_types_identity_consumer"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
core03 = { package = "irig106-core", path = ''' + json.dumps(str(ROOT / "crates/irig106-core")) + ''' }
old_types = { package = "irig106-types", version = "=0.1.0", default-features = false }
new_types = { package = "irig106-types", version = "=0.2.0", default-features = false }
''')
        source = root / "src/lib.rs"
        positive = '''pub fn rtc(h: &core03::Header) -> new_types::Rtc { h.rtc() }
pub fn facts(p: &core03::Packet) -> new_types::PacketFacts { p.packet_facts() }
'''
        source.write_text(positive)
        env = os.environ | {"CARGO_BUILD_JOBS": "2", "CARGO_TARGET_DIR": str(root / "target")}
        command = ["cargo", "check", "--manifest-path", str(root / "Cargo.toml")]
        subprocess.run(command, env=env, check=True, timeout=120)
        source.write_text(positive + '''pub fn old_rtc(h: &core03::Header) -> old_types::Rtc { h.rtc() }
''')
        failed = subprocess.run(command + ["--locked"], env=env, capture_output=True,
                                text=True, timeout=120)
        if failed.returncode == 0 or not all(term in failed.stderr for term in
                                           ["error[E0308]", "old_rtc", "irig106_types"]):
            raise AssertionError("Expected compiler rejection of types-0.1 Rtc identity")
        print(failed.stderr)
        print("types-0.2 Rtc/PacketFacts accepted; types-0.1 Rtc rejected with E0308")


if __name__ == "__main__":
    main()
