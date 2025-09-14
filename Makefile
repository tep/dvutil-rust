# Makefile for dvutil Rust version
# Provides convenient targets for common development tasks

.PHONY: all build debug release test clean install demo docs lint fmt deps help

# Default target
all: fmt lint test build

# Check system dependencies
deps:
	@./build.sh deps

# Clean build artifacts
clean:
	@./build.sh clean

# Run tests
test:
	@./build.sh test

# Run tests with coverage
test-coverage:
	@./build.sh test-cov

# Build debug version
debug:
	@./build.sh debug

# Build release version (default)
build: release

# Build release version
release:
	@./build.sh release

# Build with all features
full:
	@./build.sh full

# Install locally
install:
	@./build.sh install

# Run demo example
demo:
	@./build.sh demo

# Format code
fmt:
	@./build.sh fmt

# Run clippy lints
lint:
	@./build.sh lint

# Generate documentation
docs:
	@./build.sh docs

# Create release package
package:
	@./build.sh package

# Show help
help:
	@./build.sh help

# Development cycle targets
check: fmt lint test

dev: debug demo

ci: deps fmt lint test build

# Direct cargo commands for power users
cargo-build:
	cargo build

cargo-test:
	cargo test

cargo-run:
	cargo run

cargo-install:
	cargo install --path .

# Example usage targets
example-local:
	cargo run

example-hosts:
	cargo run -- host1 host2

example-json:
	cargo run -- --json

# Documentation targets
readme:
	@echo "README.md is already available"
	@echo "View online documentation with: make docs"

# Quick development workflow
quick: fmt test debug

# Release workflow
release-workflow: fmt lint test build package