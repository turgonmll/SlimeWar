# SlimeWar - build the AIs (Mike 2007, the 2007 AI ported to Rust:
# mike-engine; Claude Net and Sprout: claude-engine) and the game window
# (slimewar), all Rust.
#   make               build all three into build/
#   make test          run the tests (no window is opened)
#   make linux         pack the Linux build as build/SlimeWar-linux.tar.gz
#   make windows       build the Windows version into build/win/ plus a zip
#   make android       build build/SlimeWar.apk (Android SDK and NDK needed)
#   make android-install  ...and install it on the phone over USB (adb)
#   make art           render the slimes and icons again (art/)
#   make install       install into ~/.local (see install.sh)

# cargo is in ~/.cargo/bin, which may not be on make's PATH yet
CARGO   ?= $(shell command -v cargo || echo $(HOME)/.cargo/bin/cargo)
BUILD   := build
WIN     := $(BUILD)/win
WINTARGET := x86_64-pc-windows-gnu

# The Rust parts are one workspace (Cargo.toml): builds go to target/
RUST_DEP   := Cargo.toml Cargo.lock
CLAUDE_DEP := $(wildcard claude-ai/src/*.rs claude-ai/src/*/*.rs claude-ai/nets/*.nn) claude-ai/Cargo.toml $(RUST_DEP)
MIKE_DEP   := $(wildcard mike2007/src/*.rs mike2007/src/*/*.rs) mike2007/Cargo.toml $(RUST_DEP)
GUI_DEP    := $(wildcard gui/src/*.rs) gui/build.rs gui/Cargo.toml $(RUST_DEP) \
              $(shell find assets -name '*.png') $(wildcard assets/fonts/*.ttf)

all: $(BUILD)/mike-engine $(BUILD)/claude-engine $(BUILD)/slimewar

# Mike 2007 (the 2007 AI in Rust, boards up to 64 squares)
$(BUILD)/mike-engine: $(MIKE_DEP) | $(BUILD)
	@test -x "$(CARGO)" || { echo "Rust is missing: see README.md"; exit 1; }
	$(CARGO) build --profile engine -p mike2007 --bin mike-engine
	cp target/engine/mike-engine $@

# Claude's AI (also builds claude-match, claude-datagen and claude-train in
# target/engine/)
$(BUILD)/claude-engine: $(CLAUDE_DEP) | $(BUILD)
	@test -x "$(CARGO)" || { echo "Rust is missing: see README.md"; exit 1; }
	$(CARGO) build --profile engine -p claude-ataxx
	cp target/engine/claude-engine $@

# The game window. The sprites in assets/ are built into it.
$(BUILD)/slimewar: $(GUI_DEP) | $(BUILD)
	@test -x "$(CARGO)" || { echo "Rust is missing: see README.md"; exit 1; }
	$(CARGO) build --release -p slimewar
	cp target/release/slimewar $@

# The Jelly, Ink and Retro looks and the icons, computed by art/ (a few minutes
# at most). Their pictures are in git: only needed after changing art/.
art:
	$(CARGO) run --release -p slimewar-art -- .

$(BUILD) $(WIN):
	mkdir -p $@

# --- Linux download: the three programs side by side (the window finds the
# engines next to itself). Needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12).
linux: $(BUILD)/SlimeWar-linux.tar.gz

$(BUILD)/SlimeWar-linux.tar.gz: $(BUILD)/slimewar $(BUILD)/mike-engine $(BUILD)/claude-engine COPYING
	rm -rf $(BUILD)/tar && mkdir -p $(BUILD)/tar/SlimeWar
	cp $^ $(BUILD)/tar/SlimeWar/
	printf 'SlimeWar\n\nRun ./slimewar to play. Keep mike-engine and claude-engine (the AIs)\nin the same folder. Needs a 64-bit PC with glibc 2.35 or newer\n(Ubuntu 22.04, Debian 12, Fedora 36 or later).\nLogs: ~/.local/state/slimewar/\n' > $(BUILD)/tar/SlimeWar/README.txt
	rm -f $@ && tar -czf $@ --owner=0 --group=0 -C $(BUILD)/tar SlimeWar
	rm -rf $(BUILD)/tar

# --- Windows (cross-built with MinGW-w64; each program is a single .exe file)
windows: $(WIN)/mike-engine.exe $(WIN)/claude-engine.exe $(WIN)/slimewar.exe $(BUILD)/SlimeWar-windows.zip

$(WIN)/mike-engine.exe: $(MIKE_DEP) | $(WIN)
	$(CARGO) build --profile engine -p mike2007 --bin mike-engine --target $(WINTARGET)
	cp target/$(WINTARGET)/engine/mike-engine.exe $@

$(WIN)/claude-engine.exe: $(CLAUDE_DEP) | $(WIN)
	$(CARGO) build --profile engine -p claude-ataxx --bin claude-engine --target $(WINTARGET)
	cp target/$(WINTARGET)/engine/claude-engine.exe $@

$(WIN)/slimewar.exe: $(GUI_DEP) | $(WIN)
	$(CARGO) build --release -p slimewar --target $(WINTARGET)
	cp target/$(WINTARGET)/release/slimewar.exe $@

$(BUILD)/SlimeWar-windows.zip: $(WIN)/mike-engine.exe $(WIN)/claude-engine.exe $(WIN)/slimewar.exe COPYING
	rm -rf $(BUILD)/zip && mkdir -p $(BUILD)/zip/SlimeWar
	cp $^ $(BUILD)/zip/SlimeWar/
	printf 'SlimeWar\r\n\r\nDouble-click slimewar.exe to play. Keep mike-engine.exe and\r\nclaude-engine.exe (the AIs) in the same folder.\r\nLogs: %%LOCALAPPDATA%%\\SlimeWar\r\n' > $(BUILD)/zip/SlimeWar/README.txt
	rm -f $@ && cd $(BUILD)/zip && zip -qr ../SlimeWar-windows.zip SlimeWar
	rm -rf $(BUILD)/zip

# --- Android: the window with Claude's AI built in, one APK (android/build.sh)
android:
	android/build.sh

android-install:
	android/build.sh install

# --- tests
# window: its rules against both engines' perft, and its connection to an
# engine (claude-engine and the built-in ones); Claude's engine and Mike
# 2007: their own tests; both engines: the UAI conventions of the other
# Ataxx programs (clocks, failed positions)
test: $(BUILD)/mike-engine $(BUILD)/claude-engine
	$(CARGO) test --release -p slimewar --features builtin-ai
	$(CARGO) test --release -p claude-ataxx -p mike2007
	python3 -I tests/uai_conventions.py $(BUILD)/mike-engine $(BUILD)/claude-engine

install: all
	./install.sh

clean:
	rm -rf $(BUILD)

.PHONY: all art linux windows android android-install test install clean
