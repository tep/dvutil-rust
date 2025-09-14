mod analysis;
mod broker;
mod config;
mod libvirt;
mod output;
mod types;
mod xml_parser;

use crate::analysis::{
    analyze_storage_utilization, calculate_host_stats, calculate_summary_totals,
};
use crate::broker::HostBroker;
use crate::config::parse_args_and_config;
use crate::output::{
    create_json_error_report, create_json_output, create_json_storage_report,
    print_storage_utilization_report, print_utilization_summary,
};
use crate::types::{ConfigSource, DvutilError, Result, UtilizationSummary};

use log::{error, info};
use serde_json;
use std::process;

#[tokio::main]
async fn main() {
    // Initialize logging
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Warn) // Only show warnings and errors by default
        .init();

    if let Err(e) = run().await {
        match e {
            DvutilError::ConnectionFailure { hosts } => {
                error!("Failed to connect to hosts: {:?}", hosts);
                process::exit(1);
            }
            _ => {
                error!("Error: {}", e);
                process::exit(1);
            }
        }
    }
}

async fn run() -> Result<()> {
    // Parse configuration from command line args and config files
    let config = parse_args_and_config()?;

    // Suppress startup messages in JSON mode
    if !config.json_output {
        if config.hosts.len() == 1 {
            let host_desc = config.hosts[0].as_deref().unwrap_or("localhost");
            println!("Analyzing storage utilization on {}...", host_desc);
        } else {
            println!(
                "Analyzing storage utilization across {} hosts...",
                config.hosts.len()
            );
        }
    }

    // Create broker and add all hosts
    let mut broker = HostBroker::new();
    for hostname in &config.hosts {
        broker.add_host(hostname.clone());
    }

    // Test connections
    let success_count = broker.connect_all().await;
    let failed_connections = broker.get_failed_connections();

    // If any connections failed, abort
    if !failed_connections.is_empty() {
        if config.json_output {
            // Return JSON error for failed connections
            let error_output = serde_json::json!({
                "error": "Failed to connect to hosts",
                "failed_hosts": failed_connections,
                "status": "connection_failure"
            });
            println!("{}", serde_json::to_string_pretty(&error_output)?);
        } else {
            eprintln!("ERROR: Failed to connect to the following hosts:");
            for failed_host in &failed_connections {
                eprintln!("  - {}", failed_host);
            }
            eprintln!("Aborting analysis due to connection failures.");
        }
        return Err(DvutilError::ConnectionFailure {
            hosts: failed_connections,
        });
    }

    info!("Successfully connected to {} hosts", success_count);

    // Collect all data from hosts
    let (domains_data, storage_pools_data) = broker.get_all_data().await;

    // Generate output in requested format
    if config.json_output {
        generate_json_output(&config, &domains_data, &storage_pools_data)?;
    } else {
        generate_human_output(&config, &domains_data, &storage_pools_data)?;
    }

    // Issue warning if using default connection (not in JSON mode)
    if !config.json_output && config.source == ConfigSource::DefaultConnection {
        eprintln!("WARNING: Using default libvirt connection. Consider creating ~/.vmhosts.list");
        eprintln!("         to specify remote hosts for analysis.");
    }

    if !config.json_output {
        println!("Analysis complete.");
    }

    Ok(())
}

/// Generate JSON output
fn generate_json_output(
    config: &crate::types::Config,
    domains_data: &std::collections::HashMap<String, crate::types::DomainsData>,
    storage_pools_data: &std::collections::HashMap<String, crate::types::StoragePoolsData>,
) -> Result<()> {
    let mut reports = Vec::new();
    let mut host_stats = Vec::new();

    // Get sorted hostnames
    let mut hostnames: Vec<String> = domains_data.keys().cloned().collect();
    hostnames.sort();

    for hostname in &hostnames {
        let host_domains = domains_data.get(hostname).unwrap();
        let host_pools = storage_pools_data.get(hostname).unwrap();

        // Handle hosts with errors
        if host_domains.error.is_some() || host_pools.error.is_some() {
            let error_report = create_json_error_report(
                hostname,
                host_domains.error.clone(),
                host_pools.error.clone(),
            );
            reports.push(error_report);
            continue;
        }

        // Perform analysis and create report
        let analysis = analyze_storage_utilization(hostname, host_domains, host_pools);
        reports.push(create_json_storage_report(&analysis));

        // Calculate host stats for summary
        let stats = calculate_host_stats(hostname, &analysis, host_pools);
        host_stats.push(stats);
    }

    // Calculate summary
    let totals = calculate_summary_totals(&host_stats);
    let summary = UtilizationSummary {
        totals,
        hosts: host_stats,
    };

    // Create final output structure
    let pretty_hostnames: Vec<String> = config
        .hosts
        .iter()
        .map(|h| h.as_deref().unwrap_or("localhost").to_string())
        .collect();

    let output = create_json_output(
        reports,
        summary,
        &config.source.to_string(),
        &pretty_hostnames,
    );

    // Output JSON
    println!("{}", serde_json::to_string_pretty(&output)?);

    Ok(())
}

/// Generate human-readable output
fn generate_human_output(
    config: &crate::types::Config,
    domains_data: &std::collections::HashMap<String, crate::types::DomainsData>,
    storage_pools_data: &std::collections::HashMap<String, crate::types::StoragePoolsData>,
) -> Result<()> {
    let mut host_stats = Vec::new();

    // Get sorted hostnames
    let mut hostnames: Vec<String> = domains_data.keys().cloned().collect();
    hostnames.sort();

    // Generate per-host reports
    for hostname in &hostnames {
        let host_domains = domains_data.get(hostname).unwrap();
        let host_pools = storage_pools_data.get(hostname).unwrap();

        // Skip hosts with errors
        if host_domains.error.is_some() || host_pools.error.is_some() {
            println!("\n=== {} - ERROR ===", hostname.to_uppercase());
            if let Some(ref error) = host_domains.error {
                println!("Domain Error: {}", error);
            }
            if let Some(ref error) = host_pools.error {
                println!("Storage Pool Error: {}", error);
            }
            continue;
        }

        // Perform analysis and print report
        let analysis = analyze_storage_utilization(hostname, host_domains, host_pools);
        print_storage_utilization_report(&analysis)?;

        // Calculate host stats for summary
        let stats = calculate_host_stats(hostname, &analysis, host_pools);
        host_stats.push(stats);
    }

    // Print summary
    if !host_stats.is_empty() {
        let totals = calculate_summary_totals(&host_stats);
        let summary = UtilizationSummary {
            totals,
            hosts: host_stats,
        };
        print_utilization_summary(&summary)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_in_main() {
        // This test ensures the version is accessible
        // In a real application, you might want to test argument parsing
        assert!(true); // Placeholder test
    }
}
