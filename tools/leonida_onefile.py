#!/usr/bin/env python3
"""One-file Leonida launcher entry point."""
from __future__ import annotations

import importlib.util
import os
import shutil
import sys


def base_dir() -> str:
    override = os.environ.get("LEONIDA_REPO")
    if override:
        return override
    bundled = getattr(sys, "_MEIPASS", None)
    if bundled:
        return bundled
    return os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def install_runtime(base: str) -> str:
    folder = os.path.join(base, "d3d12", "target", "release")
    target = os.path.join(folder, "leonida.exe")
    source = os.path.join(base, "leonida-x86_64.exe")
    if os.path.isfile(source):
        os.makedirs(folder, exist_ok=True)
        shutil.copyfile(source, target)
    return target


def load_launcher(base: str):
    path = os.path.join(base, "tools", "leonida_launcher.py")
    spec = importlib.util.spec_from_file_location("leonida_launcher", path)
    if spec is None or spec.loader is None:
        raise ImportError(path)
    module = importlib.util.module_from_spec(spec)
    sys.modules["leonida_launcher"] = module
    spec.loader.exec_module(module)
    return module


def main() -> int:
    if sys.stdout is None:
        sys.stdout = open(os.devnull, "w", encoding="utf-8", newline="\n")
    if sys.stderr is None:
        sys.stderr = open(os.devnull, "w", encoding="utf-8", newline="\n")
    base = base_dir()
    os.environ["LEONIDA_REPO"] = base
    runtime = install_runtime(base)
    if not os.path.isfile(runtime):
        try:
            import tkinter.messagebox as messagebox
            messagebox.showerror("Leonida", "leonida-x86_64.exe is missing from this one-file build.")
        except Exception:
            print("leonida-x86_64.exe is missing from this one-file build.", file=sys.stderr)
        return 1
    launcher = load_launcher(base)
    return launcher.run_gui()


if __name__ == "__main__":
    raise SystemExit(main())
