# Easy launch pack

This folder makes the two `v0.3.2` variants one-click. It contains no game files. Get the game yourself.

1. Copy `leonida-x86_64.exe` from the `v0.3.2` release into `Main\`.
2. Unpack `Mendi-Leonida-v0.3.2-XEN-AMD.zip` into `XEN\`. The launcher finds `XEN\RAZDA4A XEN.bat` or
   `XEN\RAZDA4A-XEN-main\RAZDA4A XEN.bat`.
3. Run `Setup-SDKs.bat` once. It downloads Microsoft's D3D12 Agility SDK 1.620.2 from nuget.org into
   `Main\D3D12\`, checks the package and DLL hashes and the DLL's Microsoft signature, and saves Microsoft's
   licence beside them. Windows 11 can use its own runtime, Windows 10 needs this one.
4. Run `1-Run MAIN.bat` for the NVIDIA variant, or `2-Run XEN AMD.bat` for the AMD variant. Point the script at
   the folder with your own copy of the game (`game_scarlett_master.exe`). The path is remembered in
   `game-path.txt`.

Main uses `%LOCALAPPDATA%\Leonida\d3d12-easy` for caches and saves. XEN keeps its own settings inside `XEN\`.
Keep the two variants in separate folders and use one at a time.

In XEN, **F2** toggles mouse-look and **F3** the FPS overlay; `XEN\README.ru.md` and `XEN\docs\ru\` have the full
notes. In the main variant, **F1** opens settings, **F3** the numbers panel and **F4** the trainer.

Nothing here contacts Xbox Live or Rockstar services. The only downloads are Microsoft's SDK from nuget.org, with
hashes checked, and the release files you download yourself.
