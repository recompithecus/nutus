# Clip (GPUI, Rust), the screen recording editor: `denial-clip`. For
# `pkgs.callPackage`, as Markup is packaged where the phone's system is
# built: denialAppsSource is this repository, gpuiSource the GPUI it builds
# against (the fork with two-finger pan and pinch that Markup uses), and
# phonewaveSource Phonewave, which the root workspace names by path for
# Camera's braun crate.
{
  lib,
  rustPlatform,
  runCommand,
  makeWrapper,
  pkg-config,
  fontconfig,
  freetype,
  libglvnd,
  libxkbcommon,
  vulkan-loader,
  wayland,
  wl-clipboard,
  # ffmpeg and ffprobe read and write the recordings: it needs libx264, AAC
  # and, for the sound while playing, the pulse output.
  ffmpeg-headless,
  denialAppsSource,
  gpuiSource,
  phonewaveSource,
}:
let
  # denial-apps finds gpui and phonewave beside itself.
  source = runCommand "denial-clip-source" { } ''
    mkdir $out
    cp -R ${denialAppsSource} $out/denial-apps
    cp -R ${gpuiSource} $out/gpui
    cp -R ${phonewaveSource} $out/phonewave
  '';
  # Loaded with dlopen rather than recorded as ELF dependencies.
  dlopened = [
    fontconfig
    libglvnd
    libxkbcommon
    vulkan-loader
    wayland
  ];
  tools = [
    ffmpeg-headless
    wl-clipboard
  ];
in
rustPlatform.buildRustPackage {
  pname = "denial-clip";
  version = "0.1.0-${denialAppsSource.shortRev or "source"}";
  src = source;
  # Clip is a member of denial-apps' root workspace and its lock.
  sourceRoot = "denial-clip-source/denial-apps";
  cargoBuildFlags = [
    "-p"
    "clip"
  ];
  # The tests run where the denial-apps work happens (cargo test on the
  # build host); building them again here would double the build.
  doCheck = false;
  cargoLock = {
    lockFile = "${denialAppsSource}/Cargo.lock";
    # GPUI's git dependencies, each at the commit the lock names.
    allowBuiltinFetchGit = true;
  };
  nativeBuildInputs = [
    pkg-config
    makeWrapper
  ];
  buildInputs = [
    fontconfig
    freetype
    libxkbcommon
    wayland
  ];
  postInstall = ''
    assets=apps/clip
    install -Dm644 "$assets/org.denialwm.Clip.desktop" "$out/share/applications/org.denialwm.Clip.desktop"
    substituteInPlace "$out/share/applications/org.denialwm.Clip.desktop" \
      --replace-fail 'Exec=denial-clip %f' "Exec=$out/bin/denial-clip %f"
    install -Dm644 "$assets/org.denialwm.Clip.png" "$out/share/icons/hicolor/512x512/apps/org.denialwm.Clip.png"
    install -Dm644 LICENSE.md "$out/share/licenses/denial-clip/LICENSE.md"
  '';
  # GPUI opens these libraries dynamically. Clip looks up ffmpeg, ffprobe
  # and wl-copy on PATH.
  postFixup = ''
    patchelf --add-rpath ${lib.makeLibraryPath dlopened} "$out/bin/denial-clip"
    wrapProgram "$out/bin/denial-clip" --prefix PATH : ${lib.makeBinPath tools}
  '';
  # The wrapper finds its tools, the encoder Clip asks for is in this
  # ffmpeg, the desktop entry opens MP4, and a bad option stops before any
  # window opens.
  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    grep -qF ${ffmpeg-headless}/bin "$out/bin/denial-clip"
    grep -qF ${wl-clipboard}/bin "$out/bin/denial-clip"
    test -x ${ffmpeg-headless}/bin/ffprobe
    ${ffmpeg-headless}/bin/ffmpeg -hide_banner -encoders | grep -qw libx264
    grep -qxF "Exec=$out/bin/denial-clip %f" "$out/share/applications/org.denialwm.Clip.desktop"
    grep -qxF 'MimeType=video/mp4;' "$out/share/applications/org.denialwm.Clip.desktop"
    status=0
    "$out/bin/denial-clip" --no-such-option 2>usage || status=$?
    test "$status" = 2
    grep -qF 'usage: denial-clip' usage
    runHook postInstallCheck
  '';
  passthru = { inherit ffmpeg-headless wl-clipboard gpuiSource; };
  meta = {
    description = "Denial's screen recording editor";
    homepage = "https://github.com/denialwm/denial-apps";
    license = lib.licenses.gpl3Plus;
    mainProgram = "denial-clip";
    platforms = lib.platforms.linux;
  };
}
