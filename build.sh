#!/bin/bash
set -e

# Build script for dvutil Rust version
# Provides various build options and installation targets

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Helper functions
log_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

log_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $1"
}

log_warning() {
    echo -e "${YELLOW}[WARNING]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# Check system dependencies
check_dependencies() {
    log_info "Checking system dependencies..."

    # Check for pkg-config
    if ! command -v pkg-config &> /dev/null; then
        log_error "pkg-config is required but not installed"
        log_info "Install with: sudo apt-get install pkg-config (Ubuntu/Debian) or brew install pkg-config (macOS)"
        exit 1
    fi

    # Check for libvirt development headers
    if ! pkg-config --exists libvirt; then
        log_error "libvirt development headers are required but not found"
        log_info "Install with:"
        log_info "  Ubuntu/Debian: sudo apt-get install libvirt-dev"
        log_info "  RHEL/CentOS: sudo dnf install libvirt-devel"
        log_info "  macOS: brew install libvirt"
        exit 1
    fi

    # Check for Rust
    if ! command -v cargo &> /dev/null; then
        log_error "Rust is required but not installed"
        log_info "Install from: https://rustup.rs/"
        exit 1
    fi

    log_success "All dependencies found"
}

# Clean build artifacts
clean() {
    log_info "Cleaning build artifacts..."
    cargo clean
    log_success "Clean complete"
}

# Run tests
test() {
    log_info "Running tests..."
    cargo test "$@"
    log_success "Tests passed"
}

# Run tests with coverage
test_coverage() {
    log_info "Running tests with coverage..."
    if command -v cargo-tarpaulin &> /dev/null; then
        cargo tarpaulin --out Html --output-dir coverage
        log_success "Coverage report generated in coverage/"
    else
        log_warning "cargo-tarpaulin not found. Install with: cargo install cargo-tarpaulin"
        cargo test "$@"
    fi
}

# Build debug version
build_debug() {
    log_info "Building debug version..."
    cargo build "$@"
    log_success "Debug build complete: target/debug/dvutil"
}

# Build release version
build_release() {
    log_info "Building release version..."
    cargo build --release "$@"
    log_success "Release build complete: target/release/dvutil"
}

# Build with all features
build_full() {
    log_info "Building with all features..."
    cargo build --release --all-features "$@"
    log_success "Full build complete: target/release/dvutil"
}

# Install locally
install() {
    log_info "Installing dvutil..."
    cargo install --path . --force
    log_success "dvutil installed to ~/.cargo/bin/dvutil"

    # Check if ~/.cargo/bin is in PATH
    if [[ ":$PATH:" != *":$HOME/.cargo/bin:"* ]]; then
        log_warning "~/.cargo/bin is not in your PATH"
        log_info "Add this to your shell profile:"
        log_info "export PATH=\"\$HOME/.cargo/bin:\$PATH\""
    fi
}

# Run demo example
demo() {
    log_info "Running demo example..."
    cargo run --example demo
}

# Format code
format() {
    log_info "Formatting code..."
    cargo fmt
    log_success "Code formatted"
}

# Run clippy lints
lint() {
    log_info "Running clippy lints..."
    cargo clippy -- -D warnings
    log_success "No clippy warnings found"
}

# Generate documentation
docs() {
    log_info "Generating documentation..."
    cargo doc --no-deps --open
    log_success "Documentation generated and opened"
}

# Create release package
package() {
    log_info "Creating release package..."

    # Build release version
    build_release

    # Run tests
    test

    # Create package directory
    PACKAGE_NAME="dvutil-rust-$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[0].version')"
    PACKAGE_DIR="target/package/$PACKAGE_NAME"

    mkdir -p "$PACKAGE_DIR"

    # Copy files
    cp target/release/dvutil "$PACKAGE_DIR/"
    cp README.md "$PACKAGE_DIR/"
    cp LICENSE "$PACKAGE_DIR/"
    cp Cargo.toml "$PACKAGE_DIR/"

    # Create archive
    cd target/package
    tar -czf "$PACKAGE_NAME.tar.gz" "$PACKAGE_NAME"

    log_success "Package created: target/package/$PACKAGE_NAME.tar.gz"
}

# Show usage information
usage() {
    echo "Usage: $0 [command]"
    echo ""
    echo "Commands:"
    echo "  deps         Check system dependencies"
    echo "  clean        Clean build artifacts"
    echo "  test         Run tests"
    echo "  test-cov     Run tests with coverage"
    echo "  debug        Build debug version"
    echo "  release      Build release version"
    echo "  build        Build release version (alias)"
    echo "  full         Build with all features"
    echo "  install      Install locally"
    echo "  demo         Run demo example"
    echo "  fmt          Format code"
    echo "  lint         Run clippy lints"
    echo "  docs         Generate documentation"
    echo "  package      Create release package"
    echo "  all          Run fmt, lint, test, and build"
    echo "  help         Show this help"
    echo ""
    echo "Examples:"
    echo "  $0 deps       # Check dependencies"
    echo "  $0 test       # Run tests"
    echo "  $0 build      # Build release version"
    echo "  $0 install    # Install locally"
    echo "  $0 all        # Full development cycle"
}

# Run all checks and builds
all() {
    log_info "Running full development cycle..."
    check_dependencies
    format
    lint
    test
    build_release
    log_success "All checks passed and release built!"
}

# Main command handling
case "${1:-build}" in
    "deps"|"dependencies")
        check_dependencies
        ;;
    "clean")
        clean
        ;;
    "test")
        shift
        test "$@"
        ;;
    "test-cov"|"coverage")
        shift
        test_coverage "$@"
        ;;
    "debug")
        shift
        build_debug "$@"
        ;;
    "release"|"build")
        shift
        build_release "$@"
        ;;
    "full")
        shift
        build_full "$@"
        ;;
    "install")
        install
        ;;
    "demo")
        demo
        ;;
    "fmt"|"format")
        format
        ;;
    "lint"|"clippy")
        lint
        ;;
    "docs"|"doc")
        docs
        ;;
    "package")
        package
        ;;
    "all")
        all
        ;;
    "help"|"-h"|"--help")
        usage
        ;;
    *)
        log_error "Unknown command: $1"
        usage
        exit 1
        ;;
esac