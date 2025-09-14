use crate::types::{
    AnalysisMetadata, JsonDomainMapping, JsonOutput, JsonStorageReport, StorageAnalysis,
    UtilizationSummary, VolumeInfo,
};
use chrono::Utc;
use std::collections::HashMap;
use std::io;
use tabled::{Table, Tabled};
use terminal_size::{terminal_size, Height, Width as TerminalWidth};

/// Table row for domain storage mapping display
#[derive(Tabled)]
struct DomainMappingRow {
    #[tabled(rename = "Domain")]
    domain: String,
    #[tabled(rename = "Volumes")]
    volumes: String,
    #[tabled(rename = "Backing Stores")]
    backing_stores: String,
}

/// Table row for utilized volumes display
#[derive(Tabled)]
struct UtilizedVolumeRow {
    #[tabled(rename = "Pool")]
    pool: String,
    #[tabled(rename = "Volume")]
    volume: String,
    #[tabled(rename = "Size (GB)")]
    size_gb: String,
    #[tabled(rename = "State")]
    state: String,
}

/// Table row for unreferenced volumes display
#[derive(Tabled)]
struct UnreferencedVolumeRow {
    #[tabled(rename = "Pool")]
    pool: String,
    #[tabled(rename = "Volume")]
    volume: String,
    #[tabled(rename = "Size (GB)")]
    size_gb: String,
    #[tabled(rename = "Last Modified")]
    last_modified: String,
}

/// Table row for empty pools display
#[derive(Tabled)]
struct EmptyPoolRow {
    #[tabled(rename = "Pool Name")]
    pool_name: String,
    #[tabled(rename = "State")]
    state: String,
}

/// Table row for host statistics display
#[derive(Tabled)]
struct HostStatsRow {
    #[tabled(rename = "Host")]
    host: String,
    #[tabled(rename = "Domains")]
    domains: String,
    #[tabled(rename = "Pools")]
    pools: String,
    #[tabled(rename = "Total Volumes")]
    total_volumes: String,
    #[tabled(rename = "Referenced")]
    referenced: String,
    #[tabled(rename = "Unreferenced")]
    unreferenced: String,
    #[tabled(rename = "Empty Pools")]
    empty_pools: String,
    #[tabled(rename = "Storage (GB)")]
    storage_gb: String,
    #[tabled(rename = "Utilization (%)")]
    utilization_percent: String,
}

/// Table row for summary metrics display
#[derive(Tabled)]
struct SummaryRow {
    #[tabled(rename = "Metric")]
    metric: String,
    #[tabled(rename = "Count")]
    count: String,
}

/// Get terminal width with fallback
fn get_terminal_width() -> usize {
    if let Some((TerminalWidth(width), Height(_))) = terminal_size() {
        width as usize
    } else {
        80 // Fallback width
    }
}

/// Print storage utilization analysis for a single host
///
/// Mirrors the Python print_storage_utilization_report function behavior
pub fn print_storage_utilization_report(analysis: &StorageAnalysis) -> io::Result<()> {
    let hostname = &analysis.hostname;
    let terminal_width = get_terminal_width();

    println!();
    println!("{}", "=".repeat(terminal_width));
    println!("STORAGE UTILIZATION ANALYSIS: {}", hostname.to_uppercase());
    println!("{}", "=".repeat(terminal_width));

    // Section 1: Domain Storage Mapping
    println!("\n--- DOMAIN STORAGE MAPPING ---");
    if analysis.domain_storage_mapping.is_empty() {
        println!("  No domains found");
    } else {
        let mut domain_rows = Vec::new();

        for (domain_name, mapping) in &analysis.domain_storage_mapping {
            let volume_chains = &mapping.volume_chains;

            if volume_chains.is_empty() {
                // Domain with no volumes
                domain_rows.push(DomainMappingRow {
                    domain: domain_name.clone(),
                    volumes: "None".to_string(),
                    backing_stores: "None".to_string(),
                });
            } else {
                // Process each volume chain
                for (i, chain) in volume_chains.iter().enumerate() {
                    let primary_vol = &chain.primary_volume;
                    let primary_str = format!("{}/{}", primary_vol.pool, primary_vol.volume);

                    if chain.backing_stores.is_empty() {
                        // No backing stores for this volume
                        domain_rows.push(DomainMappingRow {
                            domain: if i == 0 {
                                domain_name.clone()
                            } else {
                                String::new()
                            },
                            volumes: primary_str,
                            backing_stores: "None".to_string(),
                        });
                    } else {
                        // First row: primary volume and first backing store
                        let first_backing = &chain.backing_stores[0];
                        let first_backing_str =
                            format!("{}/{}", first_backing.pool, first_backing.volume);
                        domain_rows.push(DomainMappingRow {
                            domain: if i == 0 {
                                domain_name.clone()
                            } else {
                                String::new()
                            },
                            volumes: primary_str,
                            backing_stores: first_backing_str,
                        });

                        // Subsequent rows: additional backing stores
                        for backing in &chain.backing_stores[1..] {
                            let backing_str = format!("{}/{}", backing.pool, backing.volume);
                            domain_rows.push(DomainMappingRow {
                                domain: String::new(),
                                volumes: String::new(),
                                backing_stores: backing_str,
                            });
                        }
                    }
                }
            }
        }

        if !domain_rows.is_empty() {
            let table = Table::new(domain_rows);
            println!("{}", table);
            println!();
        }
    }

    // Section 2: Utilized Pools and Volumes
    println!("\n--- UTILIZED STORAGE POOLS ---");
    if analysis.utilized_pools.is_empty() {
        println!("  No storage pools are currently being utilized");
    } else {
        let mut utilized_rows = Vec::new();
        for (pool_name, pool_info) in &analysis.utilized_pools {
            for volume in &pool_info.volumes {
                let size_gb = if volume.size_gb > 0.0 {
                    format!("{:.1}", volume.size_gb)
                } else {
                    "unknown".to_string()
                };
                utilized_rows.push(UtilizedVolumeRow {
                    pool: pool_name.clone(),
                    volume: volume.name.clone(),
                    size_gb,
                    state: pool_info.state.clone(),
                });
            }
        }

        if !utilized_rows.is_empty() {
            // Sort by pool name then volume name
            utilized_rows.sort_by(|a, b| a.pool.cmp(&b.pool).then_with(|| a.volume.cmp(&b.volume)));

            // Group by pool - blank out repeated pool names
            let mut prev_pool = String::new();
            for row in &mut utilized_rows {
                if row.pool == prev_pool {
                    row.pool = String::new();
                } else {
                    prev_pool = row.pool.clone();
                }
            }

            let table = Table::new(utilized_rows);
            println!("{}", table);
            println!();
        }
    }

    // Section 3: Unreferenced Volumes
    println!("\n--- UNREFERENCED VOLUMES ---");
    if analysis.unreferenced_volumes.is_empty() {
        println!("  All volumes are currently referenced by domains");
    } else {
        let mut unreferenced_rows = Vec::new();
        for (pool_name, volumes) in &analysis.unreferenced_volumes {
            for volume in volumes {
                let size_gb = if volume.size_gb > 0.0 {
                    format!("{:.1}", volume.size_gb)
                } else {
                    "unknown".to_string()
                };
                let mtime = volume
                    .mtime
                    .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_else(|| "unknown".to_string());

                unreferenced_rows.push(UnreferencedVolumeRow {
                    pool: pool_name.clone(),
                    volume: volume.name.clone(),
                    size_gb,
                    last_modified: mtime,
                });
            }
        }

        if !unreferenced_rows.is_empty() {
            // Sort by pool name then volume name
            unreferenced_rows
                .sort_by(|a, b| a.pool.cmp(&b.pool).then_with(|| a.volume.cmp(&b.volume)));

            // Group by pool - blank out repeated pool names
            let mut prev_pool = String::new();
            for row in &mut unreferenced_rows {
                if row.pool == prev_pool {
                    row.pool = String::new();
                } else {
                    prev_pool = row.pool.clone();
                }
            }

            let table = Table::new(unreferenced_rows);
            println!("{}", table);
            println!();

            // Summary of unreferenced storage
            let total_unreferenced_gb: f64 = analysis
                .unreferenced_volumes
                .values()
                .flatten()
                .filter(|volume| volume.size_gb > 0.0)
                .map(|volume| volume.size_gb)
                .sum();
            let volume_count: usize = analysis
                .unreferenced_volumes
                .values()
                .map(|volumes| volumes.len())
                .sum();
            println!(
                "Total Unreferenced Storage: {:.1} GB across {} volumes",
                total_unreferenced_gb, volume_count
            );
            println!();
        }
    }

    // Section 4: Empty Pools (filtered)
    let filtered_empty_pools: Vec<_> = analysis
        .empty_pools
        .iter()
        .filter(|pool| pool.name != "init" && pool.name != "default")
        .collect();

    if !filtered_empty_pools.is_empty() {
        println!("\n--- EMPTY STORAGE POOLS ---");
        let empty_pool_rows: Vec<EmptyPoolRow> = filtered_empty_pools
            .iter()
            .map(|pool| EmptyPoolRow {
                pool_name: pool.name.clone(),
                state: pool.state.clone(),
            })
            .collect();

        let table = Table::new(empty_pool_rows);
        println!("{}", table);
        println!();
    }

    Ok(())
}

/// Print utilization summary across all hosts
///
/// Mirrors the Python print_utilization_summary function behavior
pub fn print_utilization_summary(summary: &UtilizationSummary) -> io::Result<()> {
    let terminal_width = get_terminal_width();

    println!();
    println!("{}", "=".repeat(terminal_width));
    println!("STORAGE UTILIZATION SUMMARY");
    println!("{}", "=".repeat(terminal_width));

    // Print per-host breakdown
    if !summary.hosts.is_empty() {
        println!("\nPer-Host Storage Analysis:");

        let host_rows: Vec<HostStatsRow> = summary
            .hosts
            .iter()
            .map(|stat| HostStatsRow {
                host: stat.hostname.clone(),
                domains: stat.domains.to_string(),
                pools: stat.pools.to_string(),
                total_volumes: stat.total_volumes.to_string(),
                referenced: stat.referenced_volumes.to_string(),
                unreferenced: stat.unreferenced_volumes.to_string(),
                empty_pools: stat.empty_pools.to_string(),
                storage_gb: format!("{:.1}", stat.storage_gb),
                utilization_percent: format!("{:.1}%", stat.utilization_percent),
            })
            .collect();

        let table = Table::new(host_rows);
        println!("{}", table);
        println!();
    }

    // Print overall summary
    let summary_data = vec![
        SummaryRow {
            metric: "Analyzed Hosts".to_string(),
            count: summary.totals.hosts.to_string(),
        },
        SummaryRow {
            metric: "Total Domains".to_string(),
            count: summary.totals.domains.to_string(),
        },
        SummaryRow {
            metric: "Total Storage Pools".to_string(),
            count: summary.totals.pools.to_string(),
        },
        SummaryRow {
            metric: "Total Volumes".to_string(),
            count: summary.totals.volumes.to_string(),
        },
        SummaryRow {
            metric: "Referenced Volumes".to_string(),
            count: summary.totals.referenced_volumes.to_string(),
        },
        SummaryRow {
            metric: "Unreferenced Volumes".to_string(),
            count: summary.totals.unreferenced_volumes.to_string(),
        },
        SummaryRow {
            metric: "Empty Pools".to_string(),
            count: summary.totals.empty_pools.to_string(),
        },
        SummaryRow {
            metric: "Total Storage (GB)".to_string(),
            count: format!("{:.1}", summary.totals.total_storage_gb),
        },
    ];

    let table = Table::new(summary_data);
    println!("Overall Summary:");
    println!("{}", table);

    if summary.totals.volumes > 0 {
        println!(
            "\nOverall Volume Utilization: {:.1}%",
            summary.totals.overall_utilization_percent
        );

        // Storage efficiency metrics
        if summary.totals.unreferenced_volumes > 0 {
            println!(
                "Potential Storage Savings: ~{:.1} GB from cleaning unreferenced volumes",
                summary.totals.potential_savings_gb
            );
        }
    }

    println!();
    Ok(())
}

/// Convert storage analysis to JSON format
///
/// Mirrors the Python json_storage_utilization_report function behavior
pub fn create_json_storage_report(analysis: &StorageAnalysis) -> JsonStorageReport {
    // Filter domain_storage_mapping to exclude domains with no volume_chains
    let filtered_domain_mapping: HashMap<String, JsonDomainMapping> = analysis
        .domain_storage_mapping
        .iter()
        .filter_map(|(domain_name, mapping)| {
            if !mapping.volume_chains.is_empty() {
                Some((
                    domain_name.clone(),
                    JsonDomainMapping {
                        volume_chains: mapping.volume_chains.clone(),
                    },
                ))
            } else {
                None
            }
        })
        .collect();

    // Convert unreferenced_volumes from HashMap keyed by pool to flat list with pool as field
    let unreferenced_volumes_list: Vec<VolumeInfo> = analysis
        .unreferenced_volumes
        .iter()
        .flat_map(|(pool_name, volumes)| {
            volumes.iter().map(move |volume| {
                let mut volume_with_pool = volume.clone();
                volume_with_pool.pool = Some(pool_name.clone());
                volume_with_pool
            })
        })
        .collect();

    JsonStorageReport {
        hostname: analysis.hostname.clone(),
        domain_storage_mapping: filtered_domain_mapping,
        utilized_pools: analysis.utilized_pools.clone(),
        unreferenced_volumes: unreferenced_volumes_list,
        empty_pools: analysis.empty_pools.clone(),
        error: None,
        domain_error: None,
        storage_pool_error: None,
    }
}

/// Create error JSON storage report
pub fn create_json_error_report(
    hostname: &str,
    domain_error: Option<String>,
    storage_pool_error: Option<String>,
) -> JsonStorageReport {
    JsonStorageReport {
        hostname: hostname.to_string(),
        domain_storage_mapping: HashMap::new(),
        utilized_pools: HashMap::new(),
        unreferenced_volumes: Vec::new(),
        empty_pools: Vec::new(),
        error: Some(true),
        domain_error,
        storage_pool_error,
    }
}

/// Create complete JSON output structure
pub fn create_json_output(
    reports: Vec<JsonStorageReport>,
    summary: UtilizationSummary,
    source: &str,
    hostnames: &[String],
) -> JsonOutput {
    JsonOutput {
        analysis_metadata: AnalysisMetadata {
            timestamp: Utc::now(),
            source: source.to_string(),
            hostnames: hostnames.to_vec(),
        },
        host_reports: reports,
        summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        DomainStorageMapping, EmptyPool, UtilizedPool, VolumeChain, VolumeReference,
    };

    #[test]
    fn test_create_json_storage_report_filtering() {
        let mut analysis = StorageAnalysis {
            hostname: "test-host".to_string(),
            domain_storage_mapping: HashMap::new(),
            utilized_pools: HashMap::new(),
            unreferenced_volumes: HashMap::new(),
            empty_pools: Vec::new(),
        };

        // Add domain with volume chains
        analysis.domain_storage_mapping.insert(
            "vm-with-volumes".to_string(),
            DomainStorageMapping {
                pools: vec!["default".to_string()],
                volume_chains: vec![VolumeChain {
                    primary_volume: VolumeReference {
                        pool: "default".to_string(),
                        volume: "vm.qcow2".to_string(),
                    },
                    backing_stores: Vec::new(),
                }],
            },
        );

        // Add domain without volume chains
        analysis.domain_storage_mapping.insert(
            "vm-no-volumes".to_string(),
            DomainStorageMapping {
                pools: Vec::new(),
                volume_chains: Vec::new(),
            },
        );

        let json_report = create_json_storage_report(&analysis);

        // Should include domain with volume chains
        assert!(json_report
            .domain_storage_mapping
            .contains_key("vm-with-volumes"));

        // Should NOT include domain without volume chains
        assert!(!json_report
            .domain_storage_mapping
            .contains_key("vm-no-volumes"));
    }

    #[test]
    fn test_unreferenced_volumes_flattening() {
        let mut analysis = StorageAnalysis {
            hostname: "test-host".to_string(),
            domain_storage_mapping: HashMap::new(),
            utilized_pools: HashMap::new(),
            unreferenced_volumes: HashMap::new(),
            empty_pools: Vec::new(),
        };

        // Add unreferenced volumes in different pools
        analysis.unreferenced_volumes.insert(
            "default".to_string(),
            vec![VolumeInfo {
                name: "unused1.qcow2".to_string(),
                path: "/var/lib/libvirt/images/unused1.qcow2".to_string(),
                size_gb: 10.0,
                atime: None,
                mtime: None,
                pool: None,
                error: None,
            }],
        );

        analysis.unreferenced_volumes.insert(
            "backup".to_string(),
            vec![VolumeInfo {
                name: "unused2.qcow2".to_string(),
                path: "/var/lib/libvirt/images/unused2.qcow2".to_string(),
                size_gb: 20.0,
                atime: None,
                mtime: None,
                pool: None,
                error: None,
            }],
        );

        let json_report = create_json_storage_report(&analysis);

        // Should be a flat list
        assert_eq!(json_report.unreferenced_volumes.len(), 2);

        // Each volume should have pool field set
        for volume in &json_report.unreferenced_volumes {
            assert!(volume.pool.is_some());
            assert!(
                volume.pool.as_ref().unwrap() == "default"
                    || volume.pool.as_ref().unwrap() == "backup"
            );
        }
    }

    #[test]
    fn test_create_json_error_report() {
        let report = create_json_error_report(
            "failed-host",
            Some("Domain connection failed".to_string()),
            Some("Storage pool connection failed".to_string()),
        );

        assert_eq!(report.hostname, "failed-host");
        assert_eq!(report.error, Some(true));
        assert_eq!(
            report.domain_error,
            Some("Domain connection failed".to_string())
        );
        assert_eq!(
            report.storage_pool_error,
            Some("Storage pool connection failed".to_string())
        );
        assert!(report.domain_storage_mapping.is_empty());
    }
}
