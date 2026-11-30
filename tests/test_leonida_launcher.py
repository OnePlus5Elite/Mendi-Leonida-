"""tools/leonida_launcher.py: settings, the command line and the mod list (no display, no game data).

    python -I tests/test_leonida_launcher.py -v
"""
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import leonida_launcher as launcher  # noqa: E402
import leonida_onefile as onefile  # noqa: E402


def settings(**changes):
    value = dict(launcher.DEFAULTS, game_dir="D:/Games/GTA")
    value.update(changes)
    return value


class SettingsTests(unittest.TestCase):
    def test_round_trip_and_line_endings(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "sub", "launcher.json")
            launcher.save_settings(settings(dlss=False, resolution="1080", data_dir="E:/d",
                                            saves_dir="P:/progress"), path)
            with open(path, "rb") as f:
                raw = f.read()
            self.assertNotIn(b"\r", raw)
            self.assertTrue(raw.endswith(b"}\n"))
            loaded = launcher.load_settings(path)
            self.assertFalse(loaded["dlss"])
            self.assertEqual((loaded["resolution"], loaded["data_dir"], loaded["saves_dir"]),
                             ("1080", "E:/d", "P:/progress"))

    def test_missing_or_broken_file_gives_defaults(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(launcher.load_settings(os.path.join(tmp, "none.json")), launcher.DEFAULTS)
            bad = os.path.join(tmp, "bad.json")
            Path(bad).write_text("{not json", encoding="utf-8")
            self.assertEqual(launcher.load_settings(bad), launcher.DEFAULTS)

    def test_wrong_types_and_unknown_keys_are_dropped(self):
        got = launcher.normalise({"dlss": "yes", "resolution": "999", "game_dir": 5, "extra": 1, "log": True})
        self.assertEqual(got["dlss"], True)
        self.assertEqual(got["resolution"], "")
        self.assertEqual(got["game_dir"], "")
        self.assertTrue(got["log"])
        self.assertNotIn("extra", got)
        self.assertEqual(launcher.normalise([1]), launcher.DEFAULTS)

    def test_game_folder_check_finds_the_launch_executable(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertFalse(launcher.game_exe_present(tmp))
            Path(tmp, launcher.EXPECTED_EXE).write_bytes(b"")
            self.assertTrue(launcher.game_exe_present(tmp))
            self.assertEqual(launcher.game_exe_name(tmp), launcher.EXPECTED_EXE)
            with tempfile.TemporaryDirectory() as other:
                Path(other, "setup.exe").write_bytes(b"")
                game = Path(other, "Game")
                game.mkdir()
                Path(game, "MyGame.exe").write_bytes(b"x")
                Path(game, "MicrosoftGame.config").write_text("", encoding="utf-8")
                self.assertEqual(launcher.game_exe_name(str(other)), "MyGame.exe")
                self.assertTrue(launcher.game_exe_present(str(game / "MyGame.exe")))
                self.assertFalse(launcher.game_exe_present(str(game / "MicrosoftGame.config")))
            self.assertFalse(launcher.game_exe_present(""))


class CommandTests(unittest.TestCase):
    def test_default_windows_command(self):
        command = launcher.play_command(settings(), repo="R", windows=True)
        self.assertEqual(command[:6], ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                                       os.path.join("R", "scripts", "play-d3d12.ps1")])
        self.assertEqual(command[6:], ["-Game", "D:/Games/GTA"])

    def test_every_option_maps_to_its_switch(self):
        command = launcher.play_command(
            settings(data_dir="E:/d", saves_dir="P:/progress", dlss=False, ray_tracing=True, smooth_motion=True,
                     precompile=False, series_x=True, quality=True, resolution="1440", capture=True, log=True),
            repo="R", windows=True)
        self.assertEqual(command[6:], ["-Game", "D:/Games/GTA", "-Data", "E:/d", "-Saves", "P:/progress",
                                       "-NoDlss", "-RayTracing", "-SmoothMotion", "-NoPrecompile", "-SeriesX",
                                       "-Quality", "-Resolution", "1440", "-Capture", "-Log"])

    def test_the_newer_switches(self):
        got = launcher.switch_args(settings(series_s=True, series_x=True, dlss_mode="balanced", frame_gen=3,
                                            resolution="1080", aspect="21:9", present_scale="stretch",
                                            adapter="5070"))
        # Series S wins over Series X, and -Resolution is left out with a DLSS mode, as the script asks
        self.assertEqual(got, ["-SeriesS", "-Dlss", "balanced", "-FrameGen", "3", "-Aspect", "21:9",
                               "-PresentScale", "stretch", "-Adapter", "5070"])
        self.assertEqual(launcher.switch_args(settings(dlss=False, dlss_mode="quality", resolution="1080")),
                         ["-NoDlss", "-Resolution", "1080"])
        self.assertEqual(launcher.switch_args(settings(present_scale="stretch")), [])   # only with -Aspect

    def test_the_newer_settings_are_checked(self):
        got = launcher.normalise({"frame_gen": False, "dlss_mode": "max", "aspect": "21:9; calc", "adapter": 'a"b',
                                  "present_scale": "fill", "series_s": True, "series_x": True})
        self.assertEqual((got["frame_gen"], got["dlss_mode"], got["aspect"], got["adapter"], got["present_scale"]),
                         (0, "", "", "", ""))
        self.assertEqual((got["series_s"], got["series_x"]), (True, False))
        kept = launcher.normalise({"frame_gen": 4, "dlss_mode": "ultra", "aspect": " auto ", "adapter": "#1"})
        self.assertEqual((kept["frame_gen"], kept["dlss_mode"], kept["aspect"], kept["adapter"]),
                         (4, "ultra", "auto", "#1"))

    def test_switches_exist_in_the_script(self):
        text = (ROOT / "scripts" / "play-d3d12.ps1").read_text(encoding="utf-8")
        every = settings(dlss=False, ray_tracing=True, smooth_motion=True, precompile=False, series_x=True,
                         quality=True, resolution="720", capture=True, log=True, aspect="32:9",
                         present_scale="fit", adapter="#1", frame_gen=2)
        newer = settings(series_s=True, dlss_mode="quality")
        for arg in launcher.switch_args(every) + launcher.switch_args(newer):
            if arg.startswith("-") and arg[1:].isalpha():
                self.assertIn("$" + arg[1:], text, arg)
        self.assertIn("$Game", text)
        self.assertIn("$Data", text)
        self.assertIn("$Saves", text)
        self.assertIn("Find-GameExe", text)
        self.assertIn("No launch executable found", text)

    def test_force_sm66_switch(self):
        self.assertEqual(launcher.switch_args(settings(force_sm66=True)), ["-ForceSM66"])
        self.assertEqual(launcher.switch_args(settings()), [])
        self.assertFalse(launcher.normalise({"force_sm66": "yes"})["force_sm66"])
        self.assertTrue(launcher.normalise({"force_sm66": True})["force_sm66"])
        for name in ("scripts/play-d3d12.ps1", "d3d12/scripts/play-nvidia.ps1"):
            self.assertIn("$ForceSM66", (ROOT / name).read_text(encoding="utf-8"), name)
        self.assertIn("LEONIDA_FORCE_SM66",
                      (ROOT / "d3d12/scripts/play-nvidia.ps1").read_text(encoding="utf-8"))

    def test_linux_command(self):
        with tempfile.TemporaryDirectory() as tmp:
            exe = Path(tmp, "Game")
            exe.mkdir()
            exe = exe / "my-game.exe"
            exe.write_bytes(b"")
            command = launcher.play_command(settings(game_dir=tmp, series_x=True, dlss=False), repo="/r",
                                            windows=False)
        self.assertEqual(command, ["sh", os.path.join("/r", "scripts", "play-linux.sh"), str(exe), "--series-x"])

    def test_no_game_folder_is_refused(self):
        with self.assertRaises(ValueError):
            launcher.play_command(settings(game_dir="  "), windows=True)

    def test_tools(self):
        with self.assertRaises(ValueError):
            launcher.tool_command("get_dlss", repo="R", windows=True)
        self.assertTrue(launcher.tool_command("build", repo="R", windows=True)[-1].endswith("build-nvidia.ps1"))
        with self.assertRaises(ValueError):
            launcher.tool_command("build", windows=False)
        with self.assertRaises(ValueError):
            launcher.tool_command("nope", windows=True)

    def test_state_follows_the_scripts_messages(self):
        state = "Starting"
        for line, want in (("Series S, 720p. F1 in the game: settings.\n", "Starting"),
                           ("Precompiling shaders (minutes) ...\n", "Preparing shaders"),
                           ("  1000 shaders\n", "Preparing shaders"),
                           ("log: x.log\n", "Running")):
            state = launcher.state_for_line(state, line)
            self.assertEqual(state, want, line)
        self.assertEqual(launcher.state_for_line("Starting", "Building the layer (a few minutes) ...\n"),
                         "Building the runtime")


class ModsAndPicturesTests(unittest.TestCase):
    def test_list_and_toggle_mods(self):
        with tempfile.TemporaryDirectory() as tmp:
            mod = Path(tmp, "alpha")
            mod.mkdir()
            manifest = mod / "mod.json"
            manifest.write_text(json.dumps({"name": "Alpha", "archetype_swaps": [{"from": "a_b", "to": "c_d"}]}),
                                encoding="utf-8")
            Path(tmp, "broken").mkdir()
            Path(tmp, "broken", "mod.json").write_text("{", encoding="utf-8")
            Path(tmp, "notamod").mkdir()
            rows, errors = launcher.list_mods(tmp)
            self.assertEqual([(r["folder"], r["name"], r["enabled"], r["swaps"]) for r in rows],
                             [("alpha", "Alpha", True, 1)])
            self.assertEqual(len(errors), 1)
            launcher.set_mod_enabled(rows[0]["path"], False)
            self.assertFalse(json.loads(manifest.read_text(encoding="utf-8"))["enabled"])
            self.assertNotIn(b"\r", manifest.read_bytes())
            self.assertFalse(launcher.list_mods(tmp)[0][0]["enabled"])
            self.assertEqual(launcher.list_mods(os.path.join(tmp, "missing")), ([], []))

    def test_newest_picture(self):
        with tempfile.TemporaryDirectory() as tmp:
            old, new = Path(tmp, "a", "old.png"), Path(tmp, "b", "new.png")
            old.parent.mkdir()
            new.parent.mkdir()
            old.write_bytes(b"x")
            new.write_bytes(b"x")
            Path(tmp, "note.txt").write_bytes(b"x")
            os.utime(old, (1000, 1000))
            os.utime(new, (2000, 2000))
            self.assertEqual(launcher.newest_picture([tmp]), str(new))
            self.assertIsNone(launcher.newest_picture([os.path.join(tmp, "none")]))


class DiscoveryTests(unittest.TestCase):
    def make_copy(self, root, name):
        folder = Path(root, name)
        folder.mkdir(parents=True)
        (folder / "MicrosoftGame.Config").write_text("", encoding="utf-8")
        (folder / "game_scarlett_master.exe").write_bytes(b"")
        return folder

    def test_finds_one_copy_two_levels_down(self):
        with tempfile.TemporaryDirectory() as tmp:
            game = self.make_copy(tmp, "Games/MyCopy")
            self.assertEqual(launcher.detect_game_dirs([tmp]), [str(game)])

    def test_reports_every_copy_instead_of_guessing(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = self.make_copy(tmp, "Games/First")
            second = self.make_copy(tmp, "Games/Second")
            self.assertEqual(launcher.detect_game_dirs([tmp]), [str(first), str(second)])

    def test_a_folder_without_an_executable_is_not_a_copy(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp, "Games/Empty")
            folder.mkdir(parents=True)
            (folder / "MicrosoftGame.Config").write_text("", encoding="utf-8")
            self.assertEqual(launcher.detect_game_dirs([tmp]), [])

    def test_autofill_saves_a_single_copy(self):
        with tempfile.TemporaryDirectory() as tmp:
            game = self.make_copy(tmp, "Game")
            path = os.path.join(tmp, "launcher.json")
            with mock.patch.object(launcher, "detect_game_dirs", return_value=[str(game)]):
                got, found = launcher.autofill_game_dir(path)
            self.assertEqual(got["game_dir"], str(game))
            self.assertEqual(found, [str(game)])
            self.assertEqual(launcher.load_settings(path)["game_dir"], str(game))

    def test_autofill_keeps_a_manual_path(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "launcher.json")
            manual = settings(game_dir="D:/Games/Manual")
            launcher.save_settings(manual, path)
            with mock.patch.object(launcher, "detect_game_dirs", return_value=["D:/Games/Found"]):
                got, found = launcher.autofill_game_dir(path)
            self.assertEqual(got["game_dir"], "D:/Games/Manual")
            self.assertEqual(found, [])

    def test_the_other_launchers_offer_the_same_choice(self):
        html = (ROOT / "launcher" / "index.html").read_text(encoding="utf-8")
        serve = (ROOT / "launcher" / "serve.py").read_text(encoding="utf-8")
        script = (ROOT / "scripts" / "play-d3d12.ps1").read_text(encoding="utf-8")
        onefilesource = (ROOT / "tools" / "leonida_onefile.py").read_text(encoding="utf-8")
        self.assertIn("Find automatically", html)
        self.assertIn('"detect-game"', html)
        self.assertIn("def detect_game", serve)
        self.assertIn("Find-GameDirs", script)
        self.assertIn("Resolve-GameDir", script)
        self.assertIn("LEONIDA_REPO", onefilesource)

    def test_pyinstaller_analyses_the_dynamically_loaded_launcher(self):
        workflow = (ROOT / ".github" / "workflows" / "onefile-exe.yml").read_text(encoding="utf-8")
        self.assertIn("--paths tools", workflow)
        self.assertIn("--hidden-import leonida_launcher", workflow)
        self.assertIn("--hidden-import json", workflow)
        self.assertIn("--hidden-import tkinter", workflow)


class OneFileTests(unittest.TestCase):
    def test_base_dir_honours_the_repo_override(self):
        with tempfile.TemporaryDirectory() as tmp:
            with mock.patch.dict(os.environ, {"LEONIDA_REPO": tmp}):
                self.assertEqual(onefile.base_dir(), tmp)

    def test_bundled_runtime_is_installed_in_the_release_path(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp, "leonida-x86_64.exe")
            source.write_bytes(b"MZ")
            destination = onefile.install_runtime(tmp)
            self.assertEqual(destination, str(Path(tmp, "d3d12", "target", "release", "leonida.exe")))
            self.assertEqual(Path(destination).read_bytes(), b"MZ")


if __name__ == "__main__":
    unittest.main()
