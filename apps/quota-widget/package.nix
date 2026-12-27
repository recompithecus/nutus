# The AI quota home widget: `denial-quota-widget`, its catalog for the
# shell's widget picker and its user unit. For `pkgs.callPackage`;
# denialAppsSource is this repository, and nothing else is needed.
#
# The shell takes no symlinks in a catalog, and a NixOS profile is made of
# them: put this package's own share folder in the session's XDG_DATA_DIRS
# (`passthru.dataDir`), and the unit in `systemd.packages` with
# `systemd.user.services.denial-quota-widget.wantedBy`.
{
  lib,
  rustPlatform,
  runCommand,
  denialAppsSource,
}:
let
  # The crate and the one library it takes from the repository.
  source = runCommand "denial-quota-widget-source" { } ''
    mkdir -p $out/apps $out/libraries
    cp ${denialAppsSource}/Cargo.toml ${denialAppsSource}/LICENSE.md $out/
    cp -R ${denialAppsSource}/apps/quota-widget $out/apps/
    cp -R ${denialAppsSource}/libraries/denial-look $out/libraries/
  '';
in
rustPlatform.buildRustPackage (final: {
  pname = "denial-quota-widget";
  version = "0.1.0-${denialAppsSource.shortRev or "source"}";
  src = source;
  sourceRoot = "${source.name}/apps/quota-widget";
  cargoLock.lockFile = "${denialAppsSource}/apps/quota-widget/Cargo.lock";
  # The tests need fonts and run where the work happens (README.md).
  doCheck = false;
  postInstall = ''
    program=$out/lib/denial-apps/denial-quota-widget
    install -d $out/lib/denial-apps
    mv $out/bin/denial-quota-widget $program
    ln --symbolic ../lib/denial-apps/denial-quota-widget $out/bin/denial-quota-widget

    catalog=$out/share/denial/widget-providers/denial-quota
    install -Dm644 packaging/provider.json packaging/manifest.json -t $catalog
    install -Dm644 packaging/icons/quota.png -t $catalog/icons
    install -Dm644 packaging/denial-quota-widget.service -t $out/lib/systemd/user
    install -Dm644 ../../LICENSE.md -t $out/share/licenses/denial-quota-widget
    # deniald lets only this program be the provider.
    substituteInPlace $catalog/provider.json $out/lib/systemd/user/denial-quota-widget.service \
      --replace-fail /usr/lib/denial-apps/denial-quota-widget $program
  '';
  # The catalog names this program and has no links, and a bad option stops
  # before a compositor is looked for.
  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    catalog=$out/share/denial/widget-providers/denial-quota
    grep -qF "\"$out/lib/denial-apps/denial-quota-widget\"" $catalog/provider.json
    grep -qxF "ExecStart=$out/lib/denial-apps/denial-quota-widget" $out/lib/systemd/user/denial-quota-widget.service
    test -z "$(find $out/share/denial -type l)"
    status=0
    $out/bin/denial-quota-widget --no-such-option 2>usage || status=$?
    test "$status" = 2
    grep -qF 'usage: denial-quota-widget' usage
    runHook postInstallCheck
  '';
  passthru.dataDir = "${final.finalPackage}/share";
  meta = {
    description = "AI quota on Denial's home screen";
    homepage = "https://github.com/denialwm/denial-apps";
    license = lib.licenses.gpl3Plus;
    mainProgram = "denial-quota-widget";
    platforms = lib.platforms.linux;
  };
})
