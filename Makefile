SHELL := /bin/bash
ROOT := $(CURDIR)
COYOTE ?= $(HOME)/coyote-apple/target/release/coyote-apple
FFMPEG ?= $(shell command -v ffmpeg 2>/dev/null)
ifeq ($(strip $(FFMPEG)),)
FFMPEG := $(firstword $(wildcard $(HOME)/Library/*/*/lib/*/site-packages/imageio_ffmpeg/binaries/ffmpeg-*))
endif

.PHONY: all build gen demo prove prove_tokamak prove_ane_latency prove_verilog \
        prove_vde prove_gs prove_re_mitigation prove_tokamap prove_reactor_core clean

all: prove

build:
	mkdir -p build artifacts/ane artifacts/verilog artifacts/logs artifacts/certs
	rustc -O tools/gen_tokamak.rs -o build/gen_tokamak
	rustc -O tools/tokamak_udp.rs -o build/tokamak_udp
	rustc -O demo/render.rs -o build/render
	cd tools/ane_tokamak && cargo build --release --offline
	cd tools/verilog_export && cargo build --release --offline
	chmod +x tests/*.sh

gen: build
	./build/gen_tokamak "$(ROOT)" > /dev/null

demo: build
	mkdir -p demo
	FFMPEG="$(FFMPEG)" ./build/render demo/tokamak_reactor_showcase.mp4
	@if [ -n "$(FFMPEG)" ]; then FFMPEG="$(FFMPEG)" bash tests/prove_demo.sh; else echo "ffmpeg not found; set FFMPEG"; exit 1; fi

prove_tokamak: build
	COYOTE="$(COYOTE)" bash tests/prove_tokamak.sh

prove_ane_latency: build
	COYOTE="$(COYOTE)" bash tests/prove_ane_latency.sh

prove_verilog: build
	COYOTE="$(COYOTE)" bash tests/prove_verilog.sh

prove_vde: build
	COYOTE="$(COYOTE)" bash tests/prove_vde.sh

prove_gs: build
	COYOTE="$(COYOTE)" bash tests/prove_gs.sh

prove_re_mitigation: build
	COYOTE="$(COYOTE)" bash tests/prove_re_mitigation.sh

prove_tokamap: build
	COYOTE="$(COYOTE)" bash tests/prove_tokamap.sh

prove_reactor_core: demo build
	COYOTE="$(COYOTE)" bash tests/prove_reactor_core.sh

prove: prove_tokamak prove_ane_latency prove_verilog prove_vde prove_gs prove_re_mitigation prove_tokamap prove_reactor_core
	@echo "ALL TOKAMAK-REV HARNESSES PASS"

clean:
	rm -rf build artifacts
