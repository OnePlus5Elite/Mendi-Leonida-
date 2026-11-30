import os
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORKFLOW = os.path.join(ROOT, ".github", "workflows", "release-exe.yml")
HELPER = os.path.join(ROOT, "scripts", "build-release-exe.ps1")


class ReleaseExe(unittest.TestCase):
    def test_workflow_builds_and_attaches_windows_executable(self):
        with open(WORKFLOW, encoding="utf-8") as f:
            text = f.read()
        self.assertIn("  push:\n    tags:", text)
        self.assertIn("Git ref to build from (defaults to the tag)", text)
        self.assertIn("ref: ${{ inputs.ref || inputs.tag || github.ref_name }}", text)
        self.assertIn("runs-on: windows-latest", text)
        self.assertIn(
            "cargo build --release --locked --manifest-path d3d12/Cargo.toml "
            "--bin leonida --target x86_64-pc-windows-msvc",
            text,
        )
        self.assertIn("release/leonida-x86_64.exe", text)
        self.assertIn("GH_REPO: ${{ github.repository }}", text)
        self.assertIn("gh release view $env:TAG --repo $env:GH_REPO", text)
        self.assertIn("gh release upload", text)
        self.assertIn("gh release create", text)
        self.assertNotIn("            exit 0\n", text)

    def test_local_helper_uses_the_same_asset_name(self):
        with open(HELPER, "rb") as f:
            raw = f.read()
        self.assertIn(b"\r\n", raw)
        self.assertNotIn(b"\n", raw.replace(b"\r\n", b""))
        text = raw.decode("utf-8")
        self.assertIn("cargo build --release --locked", text)
        self.assertIn("leonida-x86_64.exe", text)
        self.assertIn("Get-FileHash", text)


if __name__ == "__main__":
    unittest.main()
