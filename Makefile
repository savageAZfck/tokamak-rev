SHELL := /bin/bash
ROOT := $(CURDIR)
COYOTE ?= $(HOME)/coyote-apple/target/release/coyote-apple
FFMPEG ?= $(shell command -v ffmpeg 2>/dev/null)
ifeq ($(strip $(FFMPEG)),)
FFMPEG := $(firstword $(wildcard $(HOME)/Library/*/*/lib/*/site-packages/imageio_ffmpeg/binaries/ffmpeg-*))
endif

.PHONY: all build gen demo prove prove_tokamak prove_ane_latency prove_verilog \
        prove_vde prove_gs prove_re_mitigation prove_tokamap prove_reactor_core \
        prove_hi_res prove_real_shot prove_enc_reactor prove_gyro prove_elm \
        prove_coil_revtrain prove_seu prove_divertor prove_spi prove_burn \
        prove_ecrh prove_liquid_wall prove_interlock demo_hq clean

all: prove

build:
	mkdir -p build artifacts/ane artifacts/verilog artifacts/logs artifacts/certs
	rustc -O tools/gen_tokamak.rs -o build/gen_tokamak
	rustc -O tools/tokamak_udp.rs -o build/tokamak_udp
	rustc -O tools/ingest_shot.rs -o build/ingest_shot
	rustc -O tools/mesh_witness.rs -o build/mesh_witness
	rustc -O demo/render.rs -o build/render
	rustc -O --edition 2021 demo/render_hq.rs -o build/render_hq
	cd tools/ane_tokamak && cargo build --release --offline
	cd tools/verilog_export && cargo build --release --offline
	chmod +x tests/*.sh

gen: build
	./build/gen_tokamak "$(ROOT)" > /dev/null
	./build/ingest_shot verify examples/shots/disruption_shot_01.bin examples/shots/disruption_shot_01.json > /dev/null

demo: build
	mkdir -p demo
	FFMPEG="$(FFMPEG)" ./build/render demo/tokamak_reactor_showcase.mp4
	@if [ -n "$(FFMPEG)" ]; then FFMPEG="$(FFMPEG)" bash tests/prove_demo.sh; else echo "ffmpeg not found; set FFMPEG"; exit 1; fi

demo_hq: build
	mkdir -p demo
	@if [ ! -f demo/fonts/display.bin ] || [ ! -f demo/fonts/medium.bin ] || [ ! -f demo/fonts/mono.bin ]; then swift demo/gen_font_atlas.swift demo/fonts; fi
	FFMPEG="$(FFMPEG)" ./build/render_hq demo/tokamak_reactor_showcase_4k60.mp4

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

prove_hi_res: build
	COYOTE="$(COYOTE)" bash tests/prove_hi_res.sh

prove_real_shot: build
	COYOTE="$(COYOTE)" bash tests/prove_real_shot.sh

prove_enc_reactor: build
	COYOTE="$(COYOTE)" bash tests/prove_enc_reactor.sh

prove_gyro: build
	COYOTE="$(COYOTE)" bash tests/prove_gyro.sh

prove_elm: build
	COYOTE="$(COYOTE)" bash tests/prove_elm.sh

prove_coil_revtrain: build
	COYOTE="$(COYOTE)" bash tests/prove_coil_revtrain.sh

prove_seu: build
	COYOTE="$(COYOTE)" bash tests/prove_seu.sh

prove_divertor: build
	COYOTE="$(COYOTE)" bash tests/prove_divertor.sh

prove_spi: build
	COYOTE="$(COYOTE)" bash tests/prove_spi.sh

prove_burn: build
	COYOTE="$(COYOTE)" bash tests/prove_burn.sh

prove_ecrh: build
	COYOTE="$(COYOTE)" bash tests/prove_ecrh.sh

prove_liquid_wall: build
	COYOTE="$(COYOTE)" bash tests/prove_liquid_wall.sh

prove_interlock: build
	COYOTE="$(COYOTE)" bash tests/prove_interlock.sh

prove: prove_tokamak prove_ane_latency prove_verilog prove_vde prove_gs prove_re_mitigation prove_tokamap prove_reactor_core \
       prove_hi_res prove_real_shot prove_enc_reactor prove_gyro prove_elm prove_coil_revtrain prove_seu \
       prove_divertor prove_spi prove_burn prove_ecrh prove_liquid_wall prove_interlock
	@echo "ALL TOKAMAK-REV HARNESSES PASS"

clean:
	rm -rf build artifacts
