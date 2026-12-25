# SkeuoProxy top-level Makefile (Theos / Linux / macOS build host)
#
# Usage (once toolchain is configured in WSL/Linux/macOS):
#   make rust-armv7        # Cross-compile Rust core for ARMv7 (iPhone 3GS/4/4S)
#   make rust-armv7s       # Cross-compile Rust core for ARMv7s (iPhone 5)
#   make package           # Build .app + assemble .deb via dpkg-deb
#   make clean             # Clean build staging artifacts

PACKAGE_ID      := com.skeuoproxy.app
VERSION         := 0.1.0
ARCH            := iphoneos-arm
DEB_FILE        := build/$(PACKAGE_ID)_$(VERSION)_$(ARCH).deb

RUST_TARGET_V7  := core/targets/armv7-apple-ios6.json
RUST_TARGET_V7S := core/targets/armv7s-apple-ios6.json
STAGE_DIR       := build/stage

.PHONY: all rust-armv7 rust-armv7s stage package clean check-tools

all: check-tools rust-armv7 stage package

check-tools:
	@command -v cargo >/dev/null 2>&1 || { echo "ERROR: cargo not found. Install Rust nightly + rust-src in WSL/Linux/macOS."; exit 1; }
	@command -v dpkg-deb >/dev/null 2>&1 || { echo "ERROR: dpkg-deb not found."; exit 1; }

rust-armv7:
	cd core && cargo +nightly build -Zbuild-std=std,panic_abort --release --target targets/armv7-apple-ios6.json

rust-armv7s:
	cd core && cargo +nightly build -Zbuild-std=std,panic_abort --release --target targets/armv7s-apple-ios6.json

stage:
	rm -rf $(STAGE_DIR)
	mkdir -p $(STAGE_DIR)/DEBIAN
	mkdir -p $(STAGE_DIR)/Applications/SkeuoProxy.app
	mkdir -p $(STAGE_DIR)/usr/libexec
	mkdir -p $(STAGE_DIR)/Library/LaunchDaemons
	cp -R package/DEBIAN/* $(STAGE_DIR)/DEBIAN/
	chmod 0755 $(STAGE_DIR)/DEBIAN/postinst $(STAGE_DIR)/DEBIAN/prerm
	cp package/Library/LaunchDaemons/com.skeuoproxy.core.plist $(STAGE_DIR)/Library/LaunchDaemons/
	@if [ -f core/target/armv7-apple-ios6/release/skeuoproxy-core ]; then \
		cp core/target/armv7-apple-ios6/release/skeuoproxy-core $(STAGE_DIR)/usr/libexec/skeuoproxy-core; \
		chmod 0755 $(STAGE_DIR)/usr/libexec/skeuoproxy-core; \
	else \
		echo "NOTE: Rust core binary not yet built; staging metadata only."; \
	fi
	@echo "NOTE: Compile Objective-C app with Theos/clang targeting -miphoneos-version-min=6.0 and copy into $(STAGE_DIR)/Applications/SkeuoProxy.app"

package: stage
	mkdir -p build
	dpkg-deb -b -Zgzip $(STAGE_DIR) $(DEB_FILE)
	@echo "Built package: $(DEB_FILE)"

clean:
	rm -rf build
	@if command -v cargo >/dev/null 2>&1; then cd core && cargo clean; fi
