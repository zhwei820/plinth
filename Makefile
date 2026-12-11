.DEFAULT_GOAL := help
.PHONY: help dev release watch install test test-all fmt lint doc check-release bench tidy clean

# `--new-instance`：不把打开请求交给已经在运行的 plinth，调试版自己开窗口。
ARGS ?= .

# 本机构建默认打开实验模块（内置终端、Git 等工作区同步）；EXPERIMENTAL=0 构建与正式发布相同的功能。
EXPERIMENTAL ?= 1
FEATURES := $(if $(filter 1,$(EXPERIMENTAL)),--features plinth-app/experimental-modules)

help: ## 列出可用的命令
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  \033[36m%-13s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

# 内置终端的辅助进程 `plinth-pty` 是单独的可执行文件，`cargo run` 不会构建它，要放在 plinth 旁边。
dev: ## 构建并运行调试版（ARGS=路径，默认当前目录；EXPERIMENTAL=0 关闭实验模块）
	cargo build -p plinth-pty
	cargo run $(FEATURES) -- --new-instance $(ARGS)

release: ## 构建并运行发布版（ARGS=路径，默认当前目录；EXPERIMENTAL=0 关闭实验模块）
	cargo build --release -p plinth-pty
	cargo run --release $(FEATURES) -- --new-instance $(ARGS)

watch: ## 监视代码改动，重建并刷新隔离的 Plinth Dev.app（ONCE=1 只构建打开一次，仅 macOS）
	python3 scripts/dev.py $(if $(filter 1,$(ONCE)),--once)

# 和应用菜单里「安装命令行工具」一样：`plinth` 链接到应用包里的程序。
APP_DIR ?= /Applications
BIN_DIR ?= /usr/local/bin

install: ## 构建发布版应用（含实验模块，EXPERIMENTAL=0 关闭），装到 APP_DIR（默认 /Applications），命令 plinth 链接到 BIN_DIR（仅 macOS）
	@test "$$(uname)" = Darwin || { echo "make install 只支持 macOS"; exit 1; }
	cargo xtask app $(if $(filter 1,$(EXPERIMENTAL)),--experimental)
	rm -rf "$(APP_DIR)/plinth.app"
	ditto target/release/bundle/plinth.app "$(APP_DIR)/plinth.app"
	@if [ -w "$(BIN_DIR)" ] || { [ ! -e "$(BIN_DIR)" ] && mkdir -p "$(BIN_DIR)" 2>/dev/null; }; then \
		ln -sfn "$(APP_DIR)/plinth.app/Contents/MacOS/plinth" "$(BIN_DIR)/plinth"; \
	else \
		sudo mkdir -p "$(BIN_DIR)" && sudo ln -sfn "$(APP_DIR)/plinth.app/Contents/MacOS/plinth" "$(BIN_DIR)/plinth"; \
	fi
	@echo "已安装 $(APP_DIR)/plinth.app，命令 $(BIN_DIR)/plinth"

test: ## 测试 HEAD 以来改动涉及的 crate
	cargo xtask test

test-all: ## 测试整个 workspace
	cargo xtask test --all

fmt: ## 检查格式
	cargo fmt --all --check

lint: ## clippy，警告即失败
	cargo clippy --workspace --all-targets -- -D warnings

doc: ## 生成文档，警告即失败
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

check-release: ## 校验 VERSION 与两份 CHANGELOG，跑发布脚本测试
	node release/common/check-release.mjs
	node --test release/common/release.test.mjs

bench: ## 启动、内存、滚动的性能基准
	cargo xtask bench

tidy: ## 清掉调试构建里过时的目标文件
	cargo xtask tidy

clean: ## 删除整个 target 目录（构建缓存和产物，含打好的 plinth.app）
	cargo clean
