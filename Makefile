IMAGE_NAME ?= wowl-phase0
APP_DIR ?= app
RUST_NIGHTLY ?= nightly-2026-03-10
APP_TARGET ?= thumbv7em-none-eabihf
TEMPLATE_REPO ?= https://github.com/flipperzero-rs/flipperzero-template.git

DOCKER_RUN = docker run --rm -e USER=codex -v "$(PWD):/workspace" -w /workspace $(IMAGE_NAME)
DOCKER_RUN_TTY = docker run --rm -it -e USER=codex -v "$(PWD):/workspace" -w /workspace $(IMAGE_NAME)

.PHONY: docker-build shell generate build release

docker-build:
	docker build \
		--build-arg RUST_NIGHTLY=$(RUST_NIGHTLY) \
		--build-arg APP_TARGET=$(APP_TARGET) \
		-t $(IMAGE_NAME) .

shell:
	$(DOCKER_RUN_TTY)

generate:
	mkdir -p $(APP_DIR)
	$(DOCKER_RUN) cargo generate --git $(TEMPLATE_REPO) --name wowl --destination $(APP_DIR) --init

build:
	$(DOCKER_RUN) bash -lc 'cd $(APP_DIR) && cargo build'

release:
	$(DOCKER_RUN) bash -lc 'cd $(APP_DIR) && cargo build --release'
