# Entwicklungs-, Test- und Paketbau-Umgebung für JAMMeeter.
# Zielplattform (Vorgabe): Ubuntu 26.04 LTS – PipeWire 1.6, WirePlumber 0.5,
# LSP-Plugins 1.2.27, lilv 0.26, glibc 2.43. Hier gebaute .deb/AppImages laufen
# daher auf Ubuntu 26.04 und Systemen mit glibc ≥ 2.43.
#
#   podman build -t jammeeter-dev -f Containerfile .
#   podman run --rm -it -v "$PWD":/workspace:Z jammeeter-dev
#
# Release-Pakete (GitHub: .github/workflows/release.yml) entstehen im selben Image
# auf Ubuntu 24.04 (noble: glibc 2.39, PipeWire 1.0.5). So laufen .deb und AppImage
# auch auf 24.04; das .deb lässt sich auf 24.04 und 26.04 installieren:
#   podman build --build-arg UBUNTU=24.04 -t jammeeter-release -f Containerfile .
#   podman run --rm -v "$PWD":/workspace:Z jammeeter-release make release
ARG UBUNTU=26.04
FROM ubuntu:${UBUNTU}

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH

# Pakete (--no-install-recommends hält das Image klein; alles Nötige steht hier):
# - Bauen: pipewire-rs/libspa-sys (bindgen → libclang), iced/winit (xkbcommon,
#   wayland, fontconfig); lilv-sys für crates/lm-host (LV2-Host der eigenen
#   Plugins pro Kanal), dessen Tests LSP-Plugins laden.
# - Audio in Tests: privater Daemon (scripts/with-test-daemon.sh); die Effekte sind
#   eingebaut, nur die Plugin-Audiotests setzen ein LSP-Plugin als FX ein;
#   mit Session-Manager (Programme verschieben, Default-Output): WirePlumber +
#   pipewire-pulse + pactl, gestartet in dbus-run-session. dbus-x11 erfüllt
#   WirePlumbers Session-Bus-Abhängigkeit – sonst zieht apt dbus-user-session und
#   damit systemd ins Image.
# - GUI-Tests unter Xvfb: Klicks (xdotool), Screenshots (imagemagick), xprop;
#   openbox als Fenstermanager für Plugin-Fenster (verschieben, schließen per ×)
#   (x11-utils), Software-Vulkan für wgpu, X11-Bibliotheken, die winit lädt.
# - Paketbau (packaging/build-packages.sh): dpkg-deb/dpkg-shlibdeps (dpkg-dev) für
#   das .deb, file für appimagetool; flatpak + flatpak-builder (+ elfutils für
#   eu-strip, nur empfohlen) für make flatpak
#   (packaging/build-flatpak.sh; in einem Container braucht bwrap Namensräume).
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential pkg-config clang libclang-dev \
      libpipewire-0.3-dev libspa-0.2-dev libasound2-dev liblilv-dev \
      libxkbcommon-dev libwayland-dev libfontconfig1-dev \
      ca-certificates curl git \
      pipewire pipewire-bin lsp-plugins-lv2 \
      wireplumber pipewire-pulse pulseaudio-utils dbus dbus-x11 \
      xvfb xdotool imagemagick x11-utils fonts-dejavu-core openbox \
      mesa-vulkan-drivers libvulkan1 libx11-xcb1 libxcursor1 libxi6 libxrandr2 \
      libxkbcommon-x11-0 \
      dpkg-dev file flatpak flatpak-builder elfutils \
    && rm -rf /var/lib/apt/lists/*

# Rust per rustup: die gepatchten winit/iced-Abhängigkeiten (vendor/) brauchen
# ein aktuelles stabiles Rust; rustfmt/clippy für make fmt-check/clippy.
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal \
      --default-toolchain stable --component rustfmt,clippy \
    && chmod -R a+w "$RUSTUP_HOME" "$CARGO_HOME" \
    && rustc --version && cargo --version

WORKDIR /workspace
