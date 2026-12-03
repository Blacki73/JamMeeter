FROM localhost/claude-box
# Build-Abhängigkeiten für gui2/lm-engine (pipewire-rs/libspa-sys braucht
# libpipewire-dev + libclang für bindgen; iced braucht xkbcommon/wayland/fontconfig).
# Zweiter Block: GUI-Test im Container (Xvfb + privater PipeWire-Daemon über
# scripts/with-test-daemon.sh, Screenshots/Klicks mit imagemagick/xdotool,
# Software-Vulkan für wgpu).
# liblilv-dev: LV2-Host (livi/lilv-sys) für die neue Engine, Phase 0 ff.
# wireplumber/pipewire-pulse/pulseaudio-utils/dbus: Default-Output-Diagnose (BUG-016)
# mit Session-Manager; WirePlumber braucht dort dbus-run-session.
RUN apt-get update && apt-get install -y --no-install-recommends \
      libasound2-dev pkg-config \
      libpipewire-0.3-dev libclang-dev clang build-essential \
      libxkbcommon-dev libwayland-dev libfontconfig1-dev \
      ca-certificates curl \
      xvfb pipewire pipewire-bin lsp-plugins-lv2 xdotool imagemagick \
      mesa-vulkan-drivers libvulkan1 libx11-xcb1 libxcursor1 libxi6 libxrandr2 \
      libxkbcommon-x11-0 fonts-dejavu-core x11-utils \
      liblilv-dev \
      wireplumber pipewire-pulse pulseaudio-utils dbus \
    && rm -rf /var/lib/apt/lists/*
