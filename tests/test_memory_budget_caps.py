import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def read(relative):
    return (ROOT / relative).read_text(encoding="utf-8")


class MemoryBudgetCapsTest(unittest.TestCase):
    def test_runtime_budget_constants(self):
        source = read("runtime/src/memory_figures.h")
        for line in (
            "inline constexpr std::uint64_t kRamBudgetBytes = 16ull << 30;",
            "inline constexpr std::uint64_t kVideoBudgetBytes = 8ull << 30;",
            "inline constexpr unsigned kRamBudgetMiB = 16u * 1024u;",
            "inline constexpr unsigned kVideoBudgetMiB = 8u * 1024u;",
        ):
            self.assertIn(line, source)

    def test_compile_and_title_limits_use_the_ram_cap(self):
        gate = read("runtime/src/large_module_gate.h")
        self.assertIn("leonida::kRamBudgetBytes", gate)
        self.assertGreaterEqual(gate.count("leonida::kRamBudgetBytes"), 3)
        for path in ("runtime/shims/xgameruntime.cpp", "runtime/shims/xmem.cpp"):
            source = read(path)
            self.assertIn("leonida::kRamBudgetMiB", source)
            self.assertIn("leonida::kRamBudgetBytes", source)
            self.assertNotIn("65536ULL", source)

    def test_geometry_copies_fit_the_video_cap(self):
        source = read("runtime/shims/d3d12_geometry_views.h")
        self.assertIn("uint64_t(leonida::kVideoBudgetMiB) * 3 / 8", source)
        self.assertNotIn("8192ull", source)

    def test_gpu_layer_caps_ram_texture_and_window_budgets(self):
        host = read("d3d12/crates/leonida-gpu/src/host.rs")
        self.assertIn("pub(crate) const HOST_RAM_BUDGET_BYTES: u64 = 16 * 1024 * 1024 * 1024;", host)
        self.assertIn("pub(crate) const VIDEO_BUDGET_BYTES: u64 = 8 * 1024 * 1024 * 1024;", host)
        self.assertIn("ok.then_some(m.ullAvailPhys.min(HOST_RAM_BUDGET_BYTES))", host)
        resource = read("d3d12/crates/leonida-gpu/src/resource.rs")
        self.assertIn("mb.min(crate::host::VIDEO_BUDGET_BYTES >> 22) << 20", resource)
        self.assertIn("fn texture_budget_is_capped_to_a_quarter_of_the_video_limit()", resource)
        shadow = read("d3d12/crates/leonida-gpu/src/shadow.rs")
        self.assertIn(".min(1024)", shadow)

    def test_play_scripts_clamp_the_profile(self):
        nvidia = read("d3d12/scripts/play-nvidia.ps1")
        for setting, minimum, maximum, default in (
            ("LEONIDA_TITLE_MEMORY_MB", 2048, 16384, 16384),
            ("LEONIDA_BIG_COMPILE_BUDGET_MB", 0, 12288, -1),
            ("LEONIDA_ARENA_MB", 16, 2048, 2048),
            ("LEONIDA_TITLE_WINDOWS_MB", 0, 2048, 2048),
            ("LEONIDA_GEOMETRY_MB", 1, 3072, 3072),
            ("LEONIDA_TITLE_BUFFERS_MB", 0, 512, 512),
            ("LEONIDA_CARD_BUFFERS_MB", 0, 512, 512),
            ("LEONIDA_TEXTURE_BUDGET_MB", 0, 2048, 2048),
            ("LEONIDA_WINDOWS_BAR_MB", 0, 1024, 1024),
        ):
            self.assertIn(
                f"Clamp-MemorySetting -Name {setting} -Minimum {minimum} -Maximum {maximum} -Default {default}",
                nvidia,
            )
        self.assertIn("$settings.LEONIDA_GEOMETRY_HOST = '1'", nvidia)
        self.assertIn("$settings.LEONIDA_WINDOWS_BAR_MB = '1024'", nvidia)
        linux = read("scripts/play-linux.sh")
        for setting, maximum, default in (
            ("LEONIDA_TITLE_MEMORY_MB", 16384, 16384),
            ("LEONIDA_ARENA_MB", 2048, 2048),
            ("LEONIDA_TITLE_WINDOWS_MB", 2048, 2048),
            ("LEONIDA_GEOMETRY_MB", 3072, 3072),
            ("LEONIDA_TITLE_BUFFERS_MB", 512, 512),
            ("LEONIDA_CARD_BUFFERS_MB", 512, 512),
            ("LEONIDA_TEXTURE_BUDGET_MB", 2048, 2048),
            ("LEONIDA_WINDOWS_BAR_MB", 1024, 1024),
        ):
            self.assertIn(f"cap_env {setting} {maximum} {default}", linux)
        self.assertIn("export LEONIDA_GEOMETRY_HOST=1", linux)

    def test_documentation_states_the_budget(self):
        self.assertIn("at most 16 GB of RAM and at most 8 GB of VRAM", read("README.md"))
        self.assertIn("16 GB RAM / 8 GB VRAM profile", read("docs/running.md"))
        self.assertIn("clamped to `2048..16384`", read("runtime/README.md"))
        self.assertIn("16 GB of RAM and 8 GB of VRAM", read("d3d12/README.md"))


if __name__ == "__main__":
    unittest.main()
