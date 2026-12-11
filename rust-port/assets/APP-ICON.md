# Approved NoteX application icon

`notex-icon-graffiti.png` is the approved, unchanged source. Its design record is
`notex-icon-graffiti.prompt.txt`. Do not regenerate or recolor this artwork.

Run `python rust-port/assets/generate-app-icon.py` from the project root to
regenerate `notex-icon-graffiti.ico` (Pillow is needed only for regeneration).
Each 16, 24, 32, 48, 64, 128 and 256 px frame is independently downsampled from
the source with premultiplied-alpha Lanczos filtering. Aspect ratio and alpha
are preserved; no background or border is added. Fine binding and paint texture
naturally become less visible at 16 and 24 px; there is no alternate small design.

The generator now trims unused source-canvas padding before downsampling. It
finds content with alpha greater than 1 (ignoring almost invisible export specks)
and keeps a 1% guard around that content. For the approved 1254×1254 PNG, the
viewport is `(160, 85, 876, 1080)`, making the notebook about 16% larger at the same
icon resolution. The PNG's pixels, notebook artwork, binding and green X remain
unchanged. The SVG `brand` viewBox is regenerated with this same viewport and
still references the original PNG; other SVG symbols remain unchanged.

`build.rs` copies this ICO into `OUT_DIR/notex.ico`; `notex.rc` embeds it as
resource 101. No image conversion dependency is needed for a normal Cargo build.
Window, task-switcher and tray icons use that resource, with native handles
cached separately by pixel size. The internal SVG `brand` symbol references the
approved PNG; native `svg_icons` brand requests use resource 101 without tinting.
Functional toolbar SVG symbols are unchanged.

`package-setup.ps1` uses `icon-resources.ps1` to copy the complete embedded icon
group from the packaged executable into setup, including all seven resolutions.
Installer shortcuts explicitly use the installed `NoteX.exe,0`, as do existing
uninstall and Windows shell icon registrations. ARM64 packaging uses the same
resource extraction without executing the input PE.

Version 0.1.2 allows an installed 0.1.1 release to receive the new executable;
the signed installer intentionally rejects changed binaries at the same version.
Windows may temporarily retain an old icon for an existing pinned shortcut.
Check the new executable's embedded resource independently of that shell cache.
