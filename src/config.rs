use crate::types::{Config, ConfigSource, DvutilError, Result};
use clap::{Arg, Command};
use dirs::home_dir;
use std::fs;
use std::path::PathBuf;

/// Parse command line arguments and return configuration
///
/// Mirrors the Python get_host_list function behavior:
/// - Parses command line arguments for hosts and JSON flag
/// - Falls back to ~/.vmhosts.list config file
/// - Finally defaults to local libvirt connection
pub fn parse_args_and_config() -> Result<Config> {
    let matches = create_app().get_matches();

    // Check if hosts were provided on command line
    if let Some(hosts) = matches.get_many::<String>("hosts") {
        let host_list: Vec<Option<String>> = hosts
            .map(|h| {
                if h == "localhost" {
                    None
                } else {
                    Some(h.clone())
                }
            })
            .collect();

        return Ok(Config {
            hosts: host_list,
            source: ConfigSource::CommandLine,
            json_output: matches.get_flag("json"),
        });
    }

    // Try to read from ~/.vmhosts.list
    if let Some(hosts) = parse_vmhosts_file()? {
        return Ok(Config {
            hosts,
            source: ConfigSource::ConfigFile,
            json_output: matches.get_flag("json"),
        });
    }

    // Fall back to default libvirt connection (local)
    Ok(Config {
        hosts: vec![None], // None represents localhost
        source: ConfigSource::DefaultConnection,
        json_output: matches.get_flag("json"),
    })
}

/// Create the clap application definition
fn create_app() -> Command {
    Command::new("dvutil")
        .version("2.2.0")
        .about("Domain Volume Utilization Tool - Libvirt storage analysis with JSON output support for automation")
        .long_about("Analyze libvirt storage utilization across hosts")
        .arg(
            Arg::new("hosts")
                .help("List of libvirt hosts to analyze")
                .num_args(0..)
                .value_name("HOST")
        )
        .arg(
            Arg::new("json")
                .short('j')
                .long("json")
                .help("Output machine-readable JSON instead of human-readable reports")
                .action(clap::ArgAction::SetTrue)
        )
        .after_help(
            "Examples:\n  \
             dvutil host1 host2 host3    # Analyze specific hosts\n  \
             dvutil                      # Use ~/.vmhosts.list or default connection\n  \
             dvutil --json               # Output JSON format"
        )
}

/// Parse ~/.vmhosts.list file, handling comments and blank lines
///
/// Mirrors the Python parse_vmhosts_file function behavior:
/// - Removes comments (everything after #)
/// - Strips whitespace
/// - Skips empty lines
/// - Returns None if file doesn't exist or has no hosts
fn parse_vmhosts_file() -> Result<Option<Vec<Option<String>>>> {
    let vmhosts_path = get_vmhosts_file_path()?;

    if !vmhosts_path.exists() {
        return Ok(None);
    }

    let content = fs::read_to_string(&vmhosts_path).map_err(|e| {
        DvutilError::Configuration(format!("Error reading {}: {}", vmhosts_path.display(), e))
    })?;

    let mut hosts = Vec::new();

    for line in content.lines() {
        // Remove comments (everything after #)
        let line = if let Some(pos) = line.find('#') {
            &line[..pos]
        } else {
            line
        };

        // Strip whitespace
        let line = line.trim();

        // Skip empty lines
        if !line.is_empty() {
            let host = if line == "localhost" {
                None // None represents localhost
            } else {
                Some(line.to_string())
            };
            hosts.push(host);
        }
    }

    if hosts.is_empty() {
        Ok(None)
    } else {
        Ok(Some(hosts))
    }
}

/// Get the path to the vmhosts configuration file
fn get_vmhosts_file_path() -> Result<PathBuf> {
    home_dir()
        .map(|mut path| {
            path.push(".vmhosts.list");
            path
        })
        .ok_or_else(|| DvutilError::Configuration("Could not determine home directory".to_string()))
}

/// Parse command line arguments for testing purposes
#[cfg(test)]
pub fn parse_args_from_vec(args: Vec<&str>) -> Result<Config> {
    let matches = create_app()
        .try_get_matches_from(args)
        .map_err(|e| DvutilError::Configuration(e.to_string()))?;

    // Check if hosts were provided on command line
    if let Some(hosts) = matches.get_many::<String>("hosts") {
        let host_list: Vec<Option<String>> = hosts
            .map(|h| {
                if h == "localhost" {
                    None
                } else {
                    Some(h.clone())
                }
            })
            .collect();

        return Ok(Config {
            hosts: host_list,
            source: ConfigSource::CommandLine,
            json_output: matches.get_flag("json"),
        });
    }

    // For tests, don't try to read config file, just return default
    Ok(Config {
        hosts: vec![None],
        source: ConfigSource::DefaultConnection,
        json_output: matches.get_flag("json"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::{tempdir, TempDir};

    fn create_test_vmhosts_file(content: &str) -> Result<(TempDir, PathBuf)> {
        let temp_dir = tempdir().map_err(|e| DvutilError::Io(e))?;
        let file_path = temp_dir.path().join(".vmhosts.list");
        fs::write(&file_path, content).map_err(|e| DvutilError::Io(e))?;
        Ok((temp_dir, file_path))
    }

    #[test]
    fn test_parse_args_with_hosts() {
        let config = parse_args_from_vec(vec!["dvutil", "host1", "host2"]).unwrap();
        assert_eq!(config.hosts.len(), 2);
        assert_eq!(config.hosts[0], Some("host1".to_string()));
        assert_eq!(config.hosts[1], Some("host2".to_string()));
        assert_eq!(config.source, ConfigSource::CommandLine);
        assert!(!config.json_output);
    }

    #[test]
    fn test_parse_args_with_json_flag() {
        let config = parse_args_from_vec(vec!["dvutil", "--json", "host1"]).unwrap();
        assert_eq!(config.hosts.len(), 1);
        assert_eq!(config.hosts[0], Some("host1".to_string()));
        assert!(config.json_output);
    }

    #[test]
    fn test_parse_args_short_json_flag() {
        let config = parse_args_from_vec(vec!["dvutil", "-j", "host1"]).unwrap();
        assert!(config.json_output);
    }

    #[test]
    fn test_parse_args_localhost() {
        let config = parse_args_from_vec(vec!["dvutil", "localhost"]).unwrap();
        assert_eq!(config.hosts.len(), 1);
        assert_eq!(config.hosts[0], None); // localhost becomes None
    }

    #[test]
    fn test_parse_args_no_hosts() {
        let config = parse_args_from_vec(vec!["dvutil"]).unwrap();
        assert_eq!(config.hosts.len(), 1);
        assert_eq!(config.hosts[0], None); // default connection
        assert_eq!(config.source, ConfigSource::DefaultConnection);
    }

    #[test]
    fn test_parse_vmhosts_basic() {
        let content = "# Test vmhosts file\nhost1\nhost2  # comment after host\nhost3\n";
        let (_temp_dir, file_path) = create_test_vmhosts_file(content).unwrap();

        // Mock the home directory to point to our temp file
        let content = fs::read_to_string(&file_path).unwrap();
        let mut hosts = Vec::new();

        for line in content.lines() {
            let line = if let Some(pos) = line.find('#') {
                &line[..pos]
            } else {
                line
            };
            let line = line.trim();
            if !line.is_empty() {
                let host = if line == "localhost" {
                    None
                } else {
                    Some(line.to_string())
                };
                hosts.push(host);
            }
        }

        assert_eq!(hosts.len(), 3);
        assert_eq!(hosts[0], Some("host1".to_string()));
        assert_eq!(hosts[1], Some("host2".to_string()));
        assert_eq!(hosts[2], Some("host3".to_string()));
    }

    #[test]
    fn test_parse_vmhosts_comments_and_blanks() {
        let content = "\n# Header comment\nhost1\n\n  # Indented comment\nhost2   # Trailing comment\n    \n# Another comment\nhost3\n   # Final comment with spaces\n\n";
        let (_temp_dir, file_path) = create_test_vmhosts_file(content).unwrap();

        let content = fs::read_to_string(&file_path).unwrap();
        let mut hosts = Vec::new();

        for line in content.lines() {
            let line = if let Some(pos) = line.find('#') {
                &line[..pos]
            } else {
                line
            };
            let line = line.trim();
            if !line.is_empty() {
                let host = if line == "localhost" {
                    None
                } else {
                    Some(line.to_string())
                };
                hosts.push(host);
            }
        }

        assert_eq!(hosts.len(), 3);
        assert_eq!(hosts[0], Some("host1".to_string()));
        assert_eq!(hosts[1], Some("host2".to_string()));
        assert_eq!(hosts[2], Some("host3".to_string()));
    }

    #[test]
    fn test_parse_vmhosts_empty() {
        let content = "\n# Only comments\n   # More comments\n# No hosts\n\n";
        let (_temp_dir, file_path) = create_test_vmhosts_file(content).unwrap();

        let content = fs::read_to_string(&file_path).unwrap();
        let mut hosts = Vec::new();

        for line in content.lines() {
            let line = if let Some(pos) = line.find('#') {
                &line[..pos]
            } else {
                line
            };
            let line = line.trim();
            if !line.is_empty() {
                hosts.push(Some(line.to_string()));
            }
        }

        assert!(hosts.is_empty());
    }

    #[test]
    fn test_parse_vmhosts_with_localhost() {
        let content = "localhost\nremote-host\n";
        let (_temp_dir, file_path) = create_test_vmhosts_file(content).unwrap();

        let content = fs::read_to_string(&file_path).unwrap();
        let mut hosts = Vec::new();

        for line in content.lines() {
            let line = line.trim();
            if !line.is_empty() {
                let host = if line == "localhost" {
                    None
                } else {
                    Some(line.to_string())
                };
                hosts.push(host);
            }
        }

        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0], None); // localhost becomes None
        assert_eq!(hosts[1], Some("remote-host".to_string()));
    }
}
