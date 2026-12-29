IMAGE_NAME ?= bitcoin-receive-only-dev
APP_DIR ?= app
RUST_NIGHTLY ?= nightly-2025-08-31
APP_TARGET ?= thumbv7em-none-eabihf
TEMPLATE_REPO ?= https://github.com/flipperzero-rs/flipperzero-template.git

# Named volume keeps the crates.io cache warm across ephemeral containers.
CARGO_CACHE_VOLUME ?= bitcoin-receive-only-cargo-registry
DOCKER_RUN = docker run --rm -v "$(PWD):/workspace" -v "$(CARGO_CACHE_VOLUME):/usr/local/cargo/registry" -w /workspace $(IMAGE_NAME)
DOCKER_RUN_TTY = docker run --rm -it -v "$(PWD):/workspace" -v "$(CARGO_CACHE_VOLUME):/usr/local/cargo/registry" -w /workspace $(IMAGE_NAME)

.PHONY: docker-build shell generate build release test size

docker-build:
	docker build \
		--build-arg RUST_NIGHTLY=$(RUST_NIGHTLY) \
		--build-arg APP_TARGET=$(APP_TARGET) \
		-t $(IMAGE_NAME) .

shell:
	$(DOCKER_RUN_TTY)

generate:
	mkdir -p $(APP_DIR)
	$(DOCKER_RUN) cargo generate --git $(TEMPLATE_REPO) --name bitcoin_receive_only --destination $(APP_DIR) --init

build:
	$(DOCKER_RUN) bash -lc 'cd $(APP_DIR) && cargo build'

release:
	$(DOCKER_RUN) bash -lc 'cd $(APP_DIR) && cargo build --release'

# Release build, then fail if the resident footprint (text+data+bss) exceeds
# the RAM budget in scripts/check-ram-budget.sh. CI runs the same check.
size:
	$(DOCKER_RUN) bash -lc 'cd $(APP_DIR) && cargo build --release && ../scripts/check-ram-budget.sh target/$(APP_TARGET)/release/bitcoin_receive_only.fap'

# Two suites: the app library (--lib because the [[bin]] cannot build on the
# host) and the secp256k1-vartime workspace member (unit + differential
# integration tests against k256/num-bigint).
test:
	$(DOCKER_RUN) bash -lc 'cd $(APP_DIR) && HOST_TARGET=$$(rustc -vV | sed -n "s/^host: //p") && cargo test --target "$$HOST_TARGET" --lib && cargo test -p secp256k1-vartime --target "$$HOST_TARGET"'
