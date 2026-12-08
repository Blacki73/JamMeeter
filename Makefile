# jammeeter — see CLAUDE.md for what these do and why.
# Every target is phony; cargo does the tracking.
#
# The app is the native Rust GUI (crates/gui2). Environment variables reach it
# from the command line, e.g.
#   make app LM_DIAG=1        plus a diagnostic log in the current directory
#   make app ARGS=--verbose   all info lines on the console (ARGS=--debug: debug)
#   make app LOG=debug        RUST_LOG filter, overrides ARGS

CARGO ?= cargo
# RUST_LOG for `make app`, `make run` (empty: the app's own default, status
# lines only) and `make graph` (empty: info).
LOG   ?=
# Command-line options for the app (`--verbose`, `--debug`).
ARGS  ?=
# Where `install-app` puts the binary, desktop entry and icons. The default is
# a user-local install that needs no root; for system-wide use
# `sudo make install-app PREFIX=/usr/local`.
PREFIX  ?= $(HOME)/.local
DESTDIR ?=

# Built binary (installed as `jammeeter`).
BIN ?= target/release/gui2
# Package formats `make release` builds (see packaging/build-packages.sh).
PACKAGES ?= all

.DEFAULT_GOAL := help

.PHONY: help app run graph test test-audio test-all check clippy licenses fmt fmt-check \
        icons build release deb appimage install-app uninstall-app clean

help: ## List targets
	@grep -hE '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) \
		| awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[1m%-14s\033[0m %s\n", $$1, $$2}'

# ---- running ---------------------------------------------------------------

app: ## Run the GUI (debug build) against the live PipeWire graph
	$(if $(LOG),RUST_LOG=$(LOG)) $(CARGO) run -p gui2 -- $(ARGS)

run: ## Run the already-built release binary (see `make build`)
	$(if $(LOG),RUST_LOG=$(LOG)) ./$(BIN) $(ARGS)

# ---- headless engine (no UI; drives real audio) -----------------------------

graph: ## Headless engine: state | route 1 a1 0 | gain 1 -6 | mute 1 1 | meters 1 | q
	RUST_LOG=$(or $(LOG),info) $(CARGO) run --example graph -p lm-engine

# ---- tests -----------------------------------------------------------------

test: ## All unit tests (no audio system; lm-host's tests need lsp-plugins-lv2)
	$(CARGO) test --workspace

test-audio: ## Integration tests against a private throwaway PipeWire daemon
	./scripts/with-test-daemon.sh \
		$(CARGO) test -p lm-engine --test audio -- --ignored --test-threads=1

test-all: test test-audio ## Everything, including the audio integration tests

# ---- checks ----------------------------------------------------------------

check: ## cargo check across the workspace
	$(CARGO) check --workspace --all-targets

clippy: ## cargo clippy across the workspace
	$(CARGO) clippy --workspace --all-targets

licenses: ## Regenerate the third-party license list and texts (after Cargo.lock changes)
	python3 -I scripts/licenses.py

fmt: ## Format Rust sources
	$(CARGO) fmt --all

fmt-check: ## Verify Rust formatting without writing
	$(CARGO) fmt --all --check

# ---- building --------------------------------------------------------------

icons: ## Render the program icons (packaging/icons/*.png) from Assets/Icon.svg
	$(CARGO) run --release -q -p gui2 --example render-icons -- Assets/Icon.svg packaging/icons

build: icons ## Release binary at target/release/gui2 (+ program icons)
	$(CARGO) build --release -p gui2

release: build ## Release build + packages in dist/ (PACKAGES=all | deb | appimage), see packaging/README.md
	BIN=$(BIN) ./packaging/build-packages.sh $(PACKAGES)

deb: build ## Release build + Debian/Ubuntu package in dist/
	BIN=$(BIN) ./packaging/build-packages.sh deb

appimage: build ## Release build + AppImage in dist/
	BIN=$(BIN) ./packaging/build-packages.sh appimage

install-app: build ## Install binary (as jammeeter) + desktop entry + icons into PREFIX (default ~/.local)
	./packaging/stage.sh "$(DESTDIR)" "$(PREFIX)" $(BIN)
	@# Former name (until 2026-12-05): drop an old install so the menu shows one entry.
	rm -f $(DESTDIR)$(PREFIX)/bin/linuxmeeter $(DESTDIR)$(PREFIX)/share/applications/linuxmeeter.desktop \
		$(DESTDIR)$(PREFIX)/share/icons/hicolor/*/apps/linuxmeeter.png
	rm -rf $(DESTDIR)$(PREFIX)/share/doc/linuxmeeter
	@command -v update-desktop-database >/dev/null 2>&1 \
		&& update-desktop-database -q "$(DESTDIR)$(PREFIX)/share/applications" || true
	@command -v gtk-update-icon-cache >/dev/null 2>&1 \
		&& gtk-update-icon-cache -qtf "$(DESTDIR)$(PREFIX)/share/icons/hicolor" || true
	@echo "  installed -> $(DESTDIR)$(PREFIX)/bin/jammeeter"
	@case ":$$PATH:" in \
		*":$(PREFIX)/bin:"*) ;; \
		*) printf '  \033[1;33mnote\033[0m %s is not on your PATH — add it to your shell rc\n' '$(PREFIX)/bin' ;; \
	esac

uninstall-app: ## Remove what install-app placed under PREFIX
	rm -f $(DESTDIR)$(PREFIX)/bin/jammeeter
	rm -rf $(DESTDIR)$(PREFIX)/share/doc/jammeeter
	rm -f $(DESTDIR)$(PREFIX)/share/applications/jammeeter.desktop
	rm -f $(DESTDIR)$(PREFIX)/share/icons/hicolor/512x512/apps/jammeeter.png
	rm -f $(DESTDIR)$(PREFIX)/share/icons/hicolor/128x128/apps/jammeeter.png
	rm -f $(DESTDIR)$(PREFIX)/share/icons/hicolor/32x32/apps/jammeeter.png
	@command -v update-desktop-database >/dev/null 2>&1 \
		&& update-desktop-database -q "$(DESTDIR)$(PREFIX)/share/applications" || true
	@echo "  removed from $(DESTDIR)$(PREFIX)"

# ---- cleaning --------------------------------------------------------------

clean: ## Remove build artifacts (target/, dist/)
	$(CARGO) clean
	rm -rf dist
