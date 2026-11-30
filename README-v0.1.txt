Mendi-Leonida NVIDIA 8 GB Wave32 — v0.1
=======================================

This is a separate release, not v0.3.x. It is tuned for 8 GB NVIDIA GeForce GPUs with 32-lane waves (Wave32), Windows 11, 16+ GB RAM, the Series X profile and a 1080p cap. Measured by the fork author on RTX 4060 Laptop 8 GB: about 8–10 FPS with VICTORY_TEXTURE_DROP_MIPS=2 and the 1920x1080 ladder.

Where to put it:
1. Unpack your own Xbox Series 1.0.2.1 game package to an SSD, outside C:\Program Files.
2. Copy Mendi-Leonida-NVIDIA-8GB-v0.1.exe into the same folder as game_scarlett_master.exe.
3. Double-click Mendi-Leonida-NVIDIA-8GB-v0.1.exe. It finds the game executable itself and starts the title with tuned 8 GB settings. No launcher, PowerShell script or config file is needed.

If the game executable has another name, run this from PowerShell in that folder:
  .\Mendi-Leonida-NVIDIA-8GB-v0.1.exe run "D:\path\to\your\game_scarlett_master.exe" --execute

Where the files go:
- Saves, settings and crashes.log: %LOCALAPPDATA%\victory\data
- Shader cache and translated data: %LOCALAPPDATA%\victory\cache
- The first launch warms the shader cache; later launches reuse it.

No game files are included. No Xbox Live or Rockstar services are used. The SDK/DLLs are not bundled: use the game folder you already own. The source is GPL-3.0-or-later; see LICENSE.
