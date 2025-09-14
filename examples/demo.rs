use chrono::Utc;
use dvutil::{
    analyze_storage_utilization, calculate_host_stats, calculate_summary_totals,
    print_storage_utilization_report, print_utilization_summary, DiskInfo, DomainInfo, DomainsData,
    StoragePoolInfo, StoragePoolsData, UtilizationSummary, VolumeInfo,
};
use std::collections::HashSet;

/// Demo script showing dvutil storage utilization analysis with test data
///
/// This mirrors the Python demo_test.py functionality
fn main() {
    println!("=== DVUTIL STORAGE ANALYSIS DEMO ===");
    println!("This demonstrates the storage utilization analysis with realistic test data.");
    println!();

    let (domains_data, pools_data) = create_demo_data();

    // Perform analysis
    let analysis = analyze_storage_utilization("demo-host", &domains_data, &pools_data);

    // Print the report
    if let Err(e) = print_storage_utilization_report(&analysis) {
        eprintln!("Error printing report: {}", e);
        return;
    }

    // Create and print summary
    let stats = calculate_host_stats("demo-host", &analysis, &pools_data);
    let totals = calculate_summary_totals(&[stats.clone()]);
    let summary = UtilizationSummary {
        totals,
        hosts: vec![stats],
    };

    if let Err(e) = print_utilization_summary(&summary) {
        eprintln!("Error printing summary: {}", e);
        return;
    }

    println!("\n=== ANALYSIS SUMMARY ===");
    let total_volumes: usize = pools_data.pools.iter().map(|pool| pool.volumes.len()).sum();
    let referenced_volumes: usize = analysis
        .utilized_pools
        .values()
        .map(|pool_info| pool_info.volumes.len())
        .sum();
    let unreferenced_volumes: usize = analysis
        .unreferenced_volumes
        .values()
        .map(|volumes| volumes.len())
        .sum();

    println!("Total volumes: {}", total_volumes);
    println!("Referenced volumes: {}", referenced_volumes);
    println!("Unreferenced volumes: {}", unreferenced_volumes);
    println!("Empty pools: {}", analysis.empty_pools.len());

    if total_volumes > 0 {
        let utilization_pct = (referenced_volumes as f64 / total_volumes as f64) * 100.0;
        println!("Storage utilization: {:.1}%", utilization_pct);
    }
}

/// Create demo test data similar to the Python version
fn create_demo_data() -> (DomainsData, StoragePoolsData) {
    // Create referenced paths sets
    let mut web_server_paths = HashSet::new();
    web_server_paths.insert("/var/lib/libvirt/images/web-server.qcow2".to_string());
    web_server_paths.insert("/var/lib/libvirt/images/ubuntu-template.qcow2".to_string());

    let mut database_paths = HashSet::new();
    database_paths.insert("/var/lib/libvirt/images/database.qcow2".to_string());
    database_paths.insert("/var/lib/libvirt/images/database-data.raw".to_string());

    let domains_data = DomainsData {
        domains: vec![
            DomainInfo {
                name: "web-server".to_string(),
                state: "running".to_string(),
                disks: vec![DiskInfo {
                    device: "disk".to_string(),
                    source: Some("/var/lib/libvirt/images/web-server.qcow2".to_string()),
                    target: Some("vda".to_string()),
                    backing_stores: vec![
                        "/var/lib/libvirt/images/ubuntu-template.qcow2".to_string()
                    ],
                    all_paths: vec![
                        "/var/lib/libvirt/images/web-server.qcow2".to_string(),
                        "/var/lib/libvirt/images/ubuntu-template.qcow2".to_string(),
                    ],
                    error: None,
                }],
                referenced_paths: web_server_paths,
                error: None,
            },
            DomainInfo {
                name: "database".to_string(),
                state: "running".to_string(),
                disks: vec![
                    DiskInfo {
                        device: "disk".to_string(),
                        source: Some("/var/lib/libvirt/images/database.qcow2".to_string()),
                        target: Some("vda".to_string()),
                        backing_stores: vec![],
                        all_paths: vec!["/var/lib/libvirt/images/database.qcow2".to_string()],
                        error: None,
                    },
                    DiskInfo {
                        device: "disk".to_string(),
                        source: Some("/var/lib/libvirt/images/database-data.raw".to_string()),
                        target: Some("vdb".to_string()),
                        backing_stores: vec![],
                        all_paths: vec!["/var/lib/libvirt/images/database-data.raw".to_string()],
                        error: None,
                    },
                ],
                referenced_paths: database_paths,
                error: None,
            },
            DomainInfo {
                name: "old-test-vm".to_string(),
                state: "shutoff".to_string(),
                disks: vec![], // No disks
                referenced_paths: HashSet::new(),
                error: None,
            },
        ],
        error: None,
    };

    let pools_data = StoragePoolsData {
        pools: vec![
            StoragePoolInfo {
                name: "default".to_string(),
                state: "active".to_string(),
                volumes: vec![
                    VolumeInfo {
                        name: "web-server.qcow2".to_string(),
                        path: "/var/lib/libvirt/images/web-server.qcow2".to_string(),
                        size_gb: 20.0,
                        atime: None,
                        mtime: Some(Utc::now()),
                        pool: None,
                        error: None,
                    },
                    VolumeInfo {
                        name: "database.qcow2".to_string(),
                        path: "/var/lib/libvirt/images/database.qcow2".to_string(),
                        size_gb: 15.0,
                        atime: None,
                        mtime: Some(Utc::now()),
                        pool: None,
                        error: None,
                    },
                    VolumeInfo {
                        name: "unused-backup.qcow2".to_string(),
                        path: "/var/lib/libvirt/images/unused-backup.qcow2".to_string(),
                        size_gb: 25.0,
                        atime: None,
                        mtime: Some(Utc::now()),
                        pool: None,
                        error: None,
                    },
                ],
                volume_error: None,
                error: None,
            },
            StoragePoolInfo {
                name: "templates".to_string(),
                state: "active".to_string(),
                volumes: vec![VolumeInfo {
                    name: "ubuntu-template.qcow2".to_string(),
                    path: "/var/lib/libvirt/images/ubuntu-template.qcow2".to_string(),
                    size_gb: 8.0,
                    atime: None,
                    mtime: Some(Utc::now()),
                    pool: None,
                    error: None,
                }],
                volume_error: None,
                error: None,
            },
            StoragePoolInfo {
                name: "data".to_string(),
                state: "active".to_string(),
                volumes: vec![VolumeInfo {
                    name: "database-data.raw".to_string(),
                    path: "/var/lib/libvirt/images/database-data.raw".to_string(),
                    size_gb: 100.0,
                    atime: None,
                    mtime: Some(Utc::now()),
                    pool: None,
                    error: None,
                }],
                volume_error: None,
                error: None,
            },
            StoragePoolInfo {
                name: "scratch".to_string(),
                state: "active".to_string(),
                volumes: vec![], // Empty pool
                volume_error: None,
                error: None,
            },
        ],
        error: None,
    };

    (domains_data, pools_data)
}
