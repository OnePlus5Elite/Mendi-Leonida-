# The Leonida Launcher

A desktop window for the port, in the usual shape of a game launcher: a narrow navigation column on the left, a hero
area with a big PLAY button, a status line and pages. It is Leonida's own design: no other company's name, logo, font
or artwork, and no game assets in the repository. The hero shows the newest screenshot you have taken (read at run
time from the runtime's `screenshots` folder next to `leonida.exe`, else `%LOCALAPPDATA%\Leonida\captures`), or a
generated gradient. It is not an official product.

## Starting it

- Windows: double-click `Leonida-v0.3.3-onefile.exe`, the only asset in the v0.3.3 release: it bundles its own runtime
  and needs no Python or Rust install. It unpacks to a temporary folder on each start.
- Windows from a checkout: double-click `Launcher.bat` at the repository root (it finds Python 3.12 or newer, like
  `Mods.bat`), or `Play.bat` to install the prebuilt runtime first.
- Linux: `python3 tools/leonida_launcher.py` (needs Tkinter: the `python3-tk` package).

The launcher itself is standard library only (`tools/leonida_launcher.py`). On first start it looks for your own game
copy in Downloads, Desktop, Documents, Games, the home folder and the top of each drive, two levels down, and saves
the only match. **Find automatically** repeats that search; **Browse ...** keeps a manual choice. When several copies
are found, the Settings page lists them and none is chosen until you pick one.

## Pages

- **Play**: PLAY runs `powershell -NoProfile -ExecutionPolicy Bypass -File scripts\play-d3d12.ps1 -Game <folder>
  -Data <folder>` plus the switches chosen in Settings (on Linux `scripts/play-linux.sh <folder>/game_scarlett_master.exe`,
  with `--series-x` if chosen). The script's output goes into the log box. The state line reads a few of the script's
  own messages: Starting, Building the runtime, Preparing shaders, Running, Exited with code N (a guess from the text;
  the log is the truth). Only one thing runs at a time: while it runs PLAY is replaced by Stop, which, after a
  confirmation, ends the process and everything it started (`taskkill /T /F`; on Linux the process group).
- **Settings**: the game folder (**Find automatically**, **Browse ...**, a list of found copies and a check that
  `game_scarlett_master.exe` is in it), the data folder
  (caches; empty = the script's default), the progress folder (saves, backups and the title's own settings; empty =
  keep them in the data folder), the mods folder, and the options of `play-d3d12.ps1`: DLSS (off is `-NoDlss`),
  `-RayTracing`, `-SmoothMotion`, shader preparation (off is `-NoPrecompile`), `-SeriesX`, `-Quality`, `-Resolution`
   (default = none), `-Capture`, `-Log` and `Force SM6.6 report` (`-ForceSM66`, Windows 10 only). The report button is
   also on the Play page, so it can be pressed just before starting. It sets `LEONIDA_FORCE_SM66=1` and skips the
   Windows 10 shader-model stop; it does not install the Agility SDK, so the runtime can still refuse SM6.6 pipelines.
   On Linux only the game folder and Series X are used.

- **Mods**: the `mods\*\mod.json` of the mods folder (this repository's `mods` unless changed), with the enabled flag
  written back as the mod manager does it (`tools/leonida_mods.py`); a button opens that manager.
- **Saves**: the D3D12 runtime's saves under the progress folder, `<progress>\data\7952987A\saves\<user id>\<configuration>\<Name>~<FNV-1a 64
  hex>\v<N>\{0, 1, manifest}` (`d3d12/crates/leonida-hle/src/modules/xgamesave.rs`; `tools/leonida_saves.py`). With no
  progress folder chosen, `<progress>` is the data folder. Containers and their blobs are listed with size, modified
  time and the newest readable version. Actions: back up one container or all (a ZIP in `<progress>\save-backups`),
  restore from a backup (confirmation, and the current saves are backed up
  first), duplicate a container under a new name, delete (the folder is moved to `save-backups\deleted`, not erased),
  export and import a single blob, and a read-only hex and strings viewer. All of them are refused while the game
  is running.
- **Tools**: fetch NVIDIA's DLSS files (`d3d12\Get-NVIDIA-DLSS.cmd`, after a confirmation: about 70 MB from NVIDIA's
  GitHub), rebuild the runtime (`d3d12\scripts\build-nvidia.ps1`), open the logs folder
  (`%LOCALAPPDATA%\Leonida\logs`) and the screenshots folder. The two scripts are Windows only.
- **About**: what the port is, that it runs your own copy, the credits (see `d3d12/README.md`) and the licence.

## Settings file

`%APPDATA%\Leonida\launcher.json` (Linux: `~/.config/leonida/launcher.json`), written when you press Save or close the
window. Unknown or mistyped keys are ignored.

## Tests

`python -I tests/test_leonida_saves.py` does the same for the Saves page on fake save trees. `python -I tests/test_leonida_launcher.py` covers the parts without a window: reading and writing the settings, the
command line each option produces (checked against the switch names in `scripts/play-d3d12.ps1`), folder discovery
with one, several and no copies, a manual path, the mod list and the newest-picture search. `python -I tests/test_launcher_serve.py` checks the HTML launcher's server, including that
backups are written under the chosen progress folder.

## Saves: what the bytes are, and what is not edited

- **Layout.** A container's folder is its name with every byte but letters, digits, `-` and `_` written `%XX` (cut at
  100 characters), `~`, and the 64-bit FNV-1a of the exact name in 16 hex digits. Inside, the highest `v<N>` whose
  `manifest` parses is the container; the manifest is u32-LE-length-prefixed strings: container name, display name,
  then the blob names, and blob `i` is the file `i`. The runtime writes a new version as `v<N>.new` and one rename
  commits it, and drops older versions the next time it opens the container. Duplicate therefore writes a folder
  with the new name's hash and a manifest naming it; any change to a blob is written the same way, as a new `v<N+1>`
  beside the old one, after a backup.
- **Blobs.** Every container measured has two: `Save Game Data` and `Save Game Header` (296 bytes). `Save Game Data`
  is an `ASAV` file ([saves.md](saves.md)). The profile and settings containers are plain ASAV (mode 1: the body is
  the record or hash-keyed JSON text, entropy 0.4 to 4.6 bits per byte). The story-save containers are mode 3 and their
  body has an entropy of 8.00: compressed or encrypted, and no format note in `docs/` names an algorithm for it.
- **Editing.** The launcher shows a packed save as "this save is packed (compressed or encrypted); editing is not
  supported" and does not try to decode, decompress or work around it. For the plain ones the ASAV header carries a
  checksum at 0x160 whose algorithm is open (docs/saves.md), and the header blob repeats the size, so the launcher
  does not edit values: that would write saves the title may reject, on the strength of a guess. What is offered is
  replacing a whole blob with a file you changed yourself (export, change, import), with the backup and the new
  version described above; a changed size no longer matches the header blob, which the page warns about.
- Nothing from a real save is in the repository: `tests/test_leonida_saves.py` builds its own fake trees.

## The HTML launcher (`launcher/`, in progress)

`launcher/index.html` is a second front end in the layout of a publisher's game launcher (a slim rail with the
game's tile, a picture over the whole window, the sections top right, the logo with a large PLAY button), and
`launcher/serve.py` the small server behind it. `python -I launcher/serve.py` serves it on 127.0.0.1 only and opens
  it in a window of its own (Edge or Chrome in app mode, else the default browser). `--no-run` only looks: PLAY and the
  tools print the command they would run. `Launcher.bat` still opens the Tkinter window above.
- On a phone, the same page becomes one column: the logo sits in a top glass pill, the sections move into a bottom
  glass tab bar above the home indicator, and every card, field and button fits the width with 44 px touch targets.
  Safe-area insets and `100dvh` keep the layout clear of the notch and the home bar; the glass is blurred, layered
  gradients with a soft highlight, not an image. It is meant for iPhone 17 in portrait, but works on any narrow screen.

- Who may ask: a request must name this machine in Host and carry the token written into the page for that run (a

  header for `/api`, a cookie for pictures and the event stream). Mods, saves and captures are named by folder, name
  or index, never by path.
- The HTML launcher writes its own log at every start: a timestamped `launcher-*.log` in `logs` under the launcher's
  data folder (`%LOCALAPPDATA%\Leonida` on Windows). Every line shown in the Log drawer is appended there as it comes;
  the Logs button opens that folder. No log is written into the repository.
- The picture behind PLAY: the one chosen in Settings, else the newest `background.webp`, `.png` or `.jpg` in the
  launcher's settings folder (`%APPDATA%\Leonida`), else the newest capture, else art the page draws. When there is
  none, the server fetches the game's key art from rockstargames.com once and keeps it there as `background.jpg` (or
  `.webp`, by what comes back); `--no-art` leaves it. The request names a plain browser and nothing about you or the
  project. The picture is never part of the repository. That download is the launcher's only internet access.
- `python -I tests/test_launcher_serve.py` covers the above without a browser or the internet.
