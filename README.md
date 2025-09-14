# dvutil - Domain Volume Utilization Tool (Rust Port)

**dvutil** is a Rust-based libvirt storage analysis tool that performs cross-referencing between virtual machine domains and their underlying storage infrastructure. It connects to multiple libvirt hosts via SSH and generates detailed storage utilization reports in both human-readable and JSON formats.

This is a complete port of the original Python dvutil to Rust, maintaining full API compatibility while providing improved performance and memory safety.

## Features

- **Multi-host Analysis**: Connects to multiple libvirt hosts simultaneously via SSH
- **Storage Cross-referencing**: Maps domains to storage pools and identifies backing store chains
- **Multiple Output Formats**: Human-readable tables and machine-readable JSON
- **Unreferenced Volume Detection**: Identifies unused volumes for cleanup
- **Comprehensive Reporting**: Domain mappings, utilized pools, unreferenced volumes, and empty pools
- **Async/Concurrent**: Leverages Rust's async capabilities for parallel host operations

## Installation

### Prerequisites

System dependencies required:
```bash
# Ubuntu/Debian
sudo apt-get install libvirt-dev pkg-config

# RHEL/CentOS/Fedora
sudo dnf install libvirt-devel pkgconfig

# macOS
brew install libvirt pkg-config
```

### From Source

```bash
# Clone and build
git clone https://github.com/tep/dvutil
cd dvutil/rust
cargo build --release

# Install binary
cargo install --path .
```

### From Crates.io

```bash
cargo install dvutil
```

## Usage

### Basic Usage

```bash
# Analyze localhost
dvutil

# Analyze specific hosts
dvutil host1 host2 host3

# JSON output for automation
dvutil --json

# JSON output with specific hosts
dvutil --json host1 host2
```

### Configuration File

Create `~/.vmhosts.list` to specify default hosts:

```
# Production hypervisors
prod-kvm-01
prod-kvm-02

# Development hosts
dev-kvm-01  # Development environment
```

The configuration file supports:
- Shell-style comments (`#`)
- Blank lines (ignored)
- One hostname per line

### Priority Order

1. **Command line arguments** - Hosts specified directly
2. **Configuration file** - `~/.vmhosts.list`
3. **Default connection** - Local libvirt connection (`qemu:///system`)

## Output Formats

### Human-readable Output

Produces formatted tables showing:

- **Domain Storage Mapping**: Which domains use which storage pools and volumes
- **Utilized Storage Pools**: Pools currently being used by running domains
- **Unreferenced Volumes**: Volumes not used by any domain (cleanup candidates)
- **Empty Storage Pools**: Pools with no volumes
- **Summary Statistics**: Overall utilization across all hosts

### JSON Output

Machine-readable format with:

```json
{
  "analysis_metadata": {
    "timestamp": "2024-01-15T10:30:00Z",
    "source": "command line",
    "hostnames": ["host1", "host2"]
  },
  "host_reports": [
    {
      "hostname": "host1",
      "domain_storage_mapping": {...},
      "utilized_pools": {...},
      "unreferenced_volumes": [...],
      "empty_pools": [...]
    }
  ],
  "summary": {
    "totals": {...},
    "hosts": [...]
  }
}
```

## Architecture

The Rust port maintains the same analysis logic as the Python version while leveraging Rust's strengths:

### Core Components

- **LibVirt Integration** (`src/libvirt.rs`): Async libvirt connections and data collection
- **Host Broker** (`src/broker.rs`): Manages multiple host connections with parallel operations
- **Analysis Engine** (`src/analysis.rs`): Storage utilization cross-referencing logic
- **XML Parser** (`src/xml_parser.rs`): Fast XML parsing for domain disk configurations
- **Output Formatters** (`src/output.rs`): Human-readable tables and JSON serialization
- **Configuration** (`src/config.rs`): Command-line and file-based configuration

### Key Improvements over Python Version

- **Performance**: Parallel host operations using Tokio async runtime
- **Memory Safety**: Rust's ownership system prevents common memory issues
- **Error Handling**: Comprehensive error types with detailed context
- **Type Safety**: Strong typing prevents runtime errors
- **Concurrent**: All network operations run concurrently
- **Resource Management**: Automatic cleanup of connections and resources

## Examples

### Run the Demo

```bash
# Run example with test data
cargo run --example demo
```

### Basic Analysis

```bash
# Analyze single host
dvutil myhost

# Multiple hosts
dvutil host1 host2 host3

# All hosts from config file
dvutil
```

### JSON for Automation

```bash
# JSON output
dvutil --json myhost | jq '.summary.totals'

# Extract unreferenced volumes
dvutil --json | jq '.host_reports[].unreferenced_volumes[]'

# Get utilization percentages
dvutil --json | jq '.summary.hosts[].utilization_percent'
```

## Development

### Running Tests

```bash
# All tests
cargo test

# Specific module tests
cargo test xml_parser
cargo test analysis

# With logging
RUST_LOG=debug cargo test
```

### Building

```bash
# Debug build
cargo build

# Optimized release
cargo build --release

# With all features
cargo build --release --all-features
```

### Code Organization

```
src/
├── main.rs           # Application entry point
├── lib.rs            # Library interface
├── types.rs          # Core data structures and types
├── libvirt.rs        # LibVirt host connections
├── broker.rs         # Multi-host connection management
├── xml_parser.rs     # Domain XML parsing
├── analysis.rs       # Storage utilization analysis
├── output.rs         # Human and JSON output formatting
└── config.rs         # Configuration and argument parsing

examples/
└── demo.rs           # Example with test data
```

## Migration from Python Version

The Rust version is a drop-in replacement:

- **Same command-line interface**: All flags and arguments work identically
- **Same configuration**: Uses the same `~/.vmhosts.list` format
- **Same JSON schema**: JSON output structure is identical
- **Same analysis logic**: Produces identical results
- **Better performance**: Significantly faster with concurrent operations

### Migration Steps

1. Install Rust version: `cargo install dvutil`
2. Test with existing config: `dvutil --json > test.json`
3. Compare with Python output to verify compatibility
4. Replace Python version in automation scripts

## Requirements

- **Rust**: 1.70.0 or later
- **LibVirt**: 6.0.0 or later
- **SSH Access**: Key-based authentication to remote hosts (no password prompts)
- **Permissions**: LibVirt connection permissions on target hosts

## Troubleshooting

### Connection Issues

```bash
# Test libvirt connectivity
virsh -c qemu+ssh://hostname/system list

# Check SSH key authentication
ssh hostname 'virsh list'

# Enable debug logging
RUST_LOG=debug dvutil hostname
```

### Build Issues

```bash
# Install system dependencies
sudo apt-get install libvirt-dev pkg-config build-essential

# Clean and rebuild
cargo clean && cargo build
```

## License

MIT License - see LICENSE file for details.

## Contributing

Contributions welcome! Please ensure:

1. Tests pass: `cargo test`
2. Code is formatted: `cargo fmt`
3. No clippy warnings: `cargo clippy`
4. Documentation updated: `cargo doc`

## Version History

- **2.2.0**: Initial Rust port with full Python compatibility
- **2.1.0**: (Python) JSON output support
- **2.0.0**: (Python) Multi-host analysis
- **1.0.0**: (Python) Initial release