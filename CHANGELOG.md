# Changelog

All notable changes to the dvutil Rust port will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.2.0] - 2024-01-15

### Added - Initial Rust Port
- Complete port of Python dvutil to Rust
- Full API compatibility with Python version 2.2.0
- Async/concurrent operations using Tokio
- Improved performance with parallel host connections
- Memory safety and type safety improvements
- Comprehensive test suite with unit tests for all modules
- Example demo application
- Build system with Makefile and shell script
- Detailed README with migration guide

### Core Features
- **LibVirt Integration**: Async libvirt connections via virt crate
- **Multi-host Analysis**: Concurrent connections to multiple libvirt hosts
- **XML Parsing**: Fast XML parsing using quick-xml
- **Storage Analysis**: Complete port of storage utilization logic
- **Output Formats**: Both human-readable tables (tabled) and JSON (serde_json)
- **Configuration**: Command-line args (clap) and config file support
- **Error Handling**: Comprehensive error types with detailed context

### Architecture
- **Modular Design**: Clean separation of concerns across modules
- **Type Safety**: Strong typing prevents runtime errors
- **Resource Management**: Automatic cleanup of connections
- **Concurrent Operations**: All network I/O runs concurrently
- **Memory Efficient**: Zero-copy parsing where possible

### Testing
- Unit tests for XML parsing with complex domain configurations
- Storage analysis tests with realistic test data
- Configuration parsing tests for various file formats
- Output formatting tests for both human and JSON formats
- Error handling tests for connection failures

### Documentation
- Comprehensive README with examples and migration guide
- Inline documentation for all public APIs
- Example code demonstrating usage
- Build and installation instructions

### Compatibility
- **Same CLI**: All command-line flags and arguments identical
- **Same Config**: Uses same ~/.vmhosts.list format
- **Same JSON**: Identical JSON output schema
- **Same Analysis**: Produces identical results to Python version
- **Drop-in Replacement**: Can replace Python version directly

### Performance Improvements
- Concurrent host connections (vs sequential in Python)
- Faster XML parsing with dedicated parser
- Reduced memory allocation with zero-copy operations
- Compiled binary vs interpreted Python
- Parallel storage pool and domain enumeration

### Known Limitations
- Requires libvirt system packages (same as Python version)
- SSH key authentication required (no password prompts)
- Minimum Rust 1.70.0 required for compilation

## Previous Versions (Python)

### [2.1.0] - 2024-01-10
- Added JSON output support for automation
- Enhanced error handling for connection failures
- Improved backing store chain analysis

### [2.0.0] - 2024-01-05
- Multi-host analysis support
- SSH-based remote connections
- Configuration file support (~/.vmhosts.list)
- Storage utilization summary statistics

### [1.0.0] - 2024-01-01
- Initial Python release
- Single host analysis
- Domain storage mapping
- Unreferenced volume detection
- Human-readable tabular output