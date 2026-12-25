# Direct ARMv7 iOS 6 build Makefile for SkeuoProxy.app (including bundled quirc QR decoder)

THEOS       ?= $(HOME)/theos
SDK         := $(if $(wildcard $(THEOS)/sdks/iPhoneOS6.1.sdk),$(THEOS)/sdks/iPhoneOS6.1.sdk,$(THEOS)/sdks/iPhoneOS9.3.sdk)
CLANG       := $(THEOS)/toolchain/linux/iphone/bin/clang
LDID        := $(THEOS)/bin/ldid
QUIRC_DIR   ?= $(HOME)/skeuo-build/deps/quirc/lib
BUILD_DIR   ?= ../build/app
APP_BUNDLE  := $(BUILD_DIR)/SkeuoProxy.app

SRCS := \
	main.m \
	AppDelegate.m \
	Theme/SPTheme.m \
	Models/SPNode.m \
	Models/SPNodeStore.m \
	Services/SPDaemonClient.m \
	Controllers/SPMainViewController.m \
	Controllers/SPNodeListViewController.m \
	Controllers/SPNodeEditViewController.m \
	Controllers/SPGroupsViewController.m \
	Controllers/SPQRScanViewController.m \
	Controllers/SPSettingsViewController.m

QUIRC_SRCS := \
	$(QUIRC_DIR)/quirc.c \
	$(QUIRC_DIR)/identify.c \
	$(QUIRC_DIR)/decode.c \
	$(QUIRC_DIR)/version_db.c

COMMON_FLAGS := \
	-target armv7-apple-ios6.0 \
	-isysroot $(SDK) \
	-miphoneos-version-min=6.0 \
	-O2 \
	-Wno-deprecated-declarations \
	-I. \
	-I$(QUIRC_DIR)

CFLAGS := $(COMMON_FLAGS) -fobjc-arc -ObjC -Wall -Wextra -Wno-unused-parameter
QUIRC_CFLAGS := $(COMMON_FLAGS) -w

LDFLAGS := \
	-target armv7-apple-ios6.0 \
	-isysroot $(SDK) \
	-miphoneos-version-min=6.0 \
	-B$(THEOS)/toolchain/linux/iphone/bin \
	-framework Foundation \
	-framework UIKit \
	-framework CoreGraphics \
	-framework QuartzCore \
	-framework AVFoundation \
	-framework AudioToolbox \
	-framework CoreMedia \
	-framework CoreVideo \
	-lobjc

OBJS := $(SRCS:.m=.o)
MEM_OBJ := $(BUILD_DIR)/mem_compat.o
QUIRC_OBJS := $(BUILD_DIR)/quirc.o $(BUILD_DIR)/identify.o $(BUILD_DIR)/decode.o $(BUILD_DIR)/version_db.o

.PHONY: all clean

all: $(APP_BUNDLE)/SkeuoProxy

%.o: %.m
	$(CLANG) $(CFLAGS) -c "$<" -o "$@"

$(MEM_OBJ): mem_compat.c
	mkdir -p "$(BUILD_DIR)"
	$(CLANG) $(COMMON_FLAGS) -fno-builtin -c "$<" -o "$@"

$(BUILD_DIR)/%.o: $(QUIRC_DIR)/%.c
	mkdir -p "$(BUILD_DIR)"
	$(CLANG) $(QUIRC_CFLAGS) -c "$<" -o "$@"

$(APP_BUNDLE)/SkeuoProxy: $(OBJS) $(QUIRC_OBJS) $(MEM_OBJ) Info.plist
	mkdir -p "$(APP_BUNDLE)"
	$(CLANG) $(OBJS) $(QUIRC_OBJS) $(MEM_OBJ) $(LDFLAGS) -o "$@"
	cp Info.plist "$(APP_BUNDLE)/Info.plist"
	cp Resources/*.png "$(APP_BUNDLE)/"
	$(LDID) -S "$@"
	rm -f $(OBJS)
	@echo "Built and signed (with quirc QR decoder): $(APP_BUNDLE)"

clean:
	rm -rf "$(BUILD_DIR)"
