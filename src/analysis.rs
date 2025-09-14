use crate::types::{
    DomainStorageMapping, DomainsData, EmptyPool, StorageAnalysis, StoragePoolsData, UtilizedPool,
    VolumeChain, VolumeInfo, VolumeReference,
};
use std::collections::{HashMap, HashSet};

/// Analyze storage utilization for a single host
///
/// This function mirrors the Python analyze_storage_utilization function:
/// - Maps domains to their storage pools and volume chains
/// - Identifies utilized pools and their referenced volumes
/// - Finds unreferenced volumes for cleanup
/// - Lists empty pools
pub fn analyze_storage_utilization(
    hostname: &str,
    domains_data: &DomainsData,
    pools_data: &StoragePoolsData,
) -> StorageAnalysis {
    let mut analysis = StorageAnalysis {
        hostname: hostname.to_string(),
        domain_storage_mapping: HashMap::new(),
        utilized_pools: HashMap::new(),
        unreferenced_volumes: HashMap::new(),
        empty_pools: Vec::new(),
    };

    // Collect all referenced paths from all domains
    let mut all_referenced_paths = HashSet::new();
    for domain in &domains_data.domains {
        all_referenced_paths.extend(domain.referenced_paths.iter().cloned());
    }

    // Create volume path -> (pool_name, volume_info) mapping
    let mut volume_path_map: HashMap<String, (String, VolumeInfo)> = HashMap::new();
    for pool in &pools_data.pools {
        let pool_name = &pool.name;
        for volume in &pool.volumes {
            volume_path_map.insert(volume.path.clone(), (pool_name.clone(), volume.clone()));
        }
    }

    // 1. Map domains to their storage pools and volumes with backing store details
    for domain in &domains_data.domains {
        let domain_name = &domain.name;
        let mut domain_pools = HashSet::new();
        let mut domain_volume_chains = Vec::new();

        // Process each disk from the domain
        for disk in &domain.disks {
            if let Some(source_path) = &disk.source {
                // Primary volume (source)
                if let Some((pool_name, volume_info)) = volume_path_map.get(source_path) {
                    domain_pools.insert(pool_name.clone());

                    // Create volume chain starting with primary volume
                    let mut volume_chain = VolumeChain {
                        primary_volume: VolumeReference {
                            pool: pool_name.clone(),
                            volume: volume_info.name.clone(),
                        },
                        backing_stores: Vec::new(),
                    };

                    // Add backing stores
                    for backing_path in &disk.backing_stores {
                        if let Some((backing_pool, backing_volume)) =
                            volume_path_map.get(backing_path)
                        {
                            domain_pools.insert(backing_pool.clone());
                            volume_chain.backing_stores.push(VolumeReference {
                                pool: backing_pool.clone(),
                                volume: backing_volume.name.clone(),
                            });
                        }
                    }

                    domain_volume_chains.push(volume_chain);
                }
            }
        }

        analysis.domain_storage_mapping.insert(
            domain_name.clone(),
            DomainStorageMapping {
                pools: domain_pools.into_iter().collect(),
                volume_chains: domain_volume_chains,
            },
        );
    }

    // 2. Find utilized pools and their referenced volumes
    for pool in &pools_data.pools {
        let pool_name = &pool.name;
        let mut referenced_volumes = Vec::new();

        for volume in &pool.volumes {
            if all_referenced_paths.contains(&volume.path) {
                referenced_volumes.push(volume.clone());
            }
        }

        if !referenced_volumes.is_empty() {
            analysis.utilized_pools.insert(
                pool_name.clone(),
                UtilizedPool {
                    state: pool.state.clone(),
                    volumes: referenced_volumes,
                },
            );
        }
    }

    // 3. Find unreferenced volumes
    for pool in &pools_data.pools {
        let pool_name = &pool.name;
        let mut unreferenced_volumes = Vec::new();

        for volume in &pool.volumes {
            if !all_referenced_paths.contains(&volume.path) {
                unreferenced_volumes.push(volume.clone());
            }
        }

        if !unreferenced_volumes.is_empty() {
            analysis
                .unreferenced_volumes
                .insert(pool_name.clone(), unreferenced_volumes);
        }
    }

    // 4. Find empty pools
    for pool in &pools_data.pools {
        if pool.volumes.is_empty() {
            analysis.empty_pools.push(EmptyPool {
                name: pool.name.clone(),
                state: pool.state.clone(),
            });
        }
    }

    analysis
}

/// Calculate host statistics for summary
pub fn calculate_host_stats(
    hostname: &str,
    analysis: &StorageAnalysis,
    pools_data: &StoragePoolsData,
) -> crate::types::HostStats {
    let host_domain_count = analysis.domain_storage_mapping.len();
    let host_pool_count = pools_data.pools.len();

    let host_volume_count: usize = pools_data.pools.iter().map(|pool| pool.volumes.len()).sum();

    let host_referenced_count: usize = analysis
        .utilized_pools
        .values()
        .map(|pool_info| pool_info.volumes.len())
        .sum();

    let host_unreferenced_count: usize = analysis
        .unreferenced_volumes
        .values()
        .map(|volumes| volumes.len())
        .sum();

    let host_empty_pools_count = analysis.empty_pools.len();

    let host_storage_gb: f64 = pools_data
        .pools
        .iter()
        .flat_map(|pool| &pool.volumes)
        .map(|volume| volume.size_gb)
        .sum();

    // Host utilization percentage
    let host_utilization = if host_volume_count > 0 {
        (host_referenced_count as f64 / host_volume_count as f64) * 100.0
    } else {
        0.0
    };

    crate::types::HostStats {
        hostname: hostname.to_string(),
        domains: host_domain_count,
        pools: host_pool_count,
        total_volumes: host_volume_count,
        referenced_volumes: host_referenced_count,
        unreferenced_volumes: host_unreferenced_count,
        empty_pools: host_empty_pools_count,
        storage_gb: (host_storage_gb * 100.0).round() / 100.0, // Round to 2 decimal places
        utilization_percent: (host_utilization * 100.0).round() / 100.0, // Round to 2 decimal places
    }
}

/// Calculate summary totals across all hosts
pub fn calculate_summary_totals(
    host_stats: &[crate::types::HostStats],
) -> crate::types::SummaryTotals {
    let hosts = host_stats.len();
    let domains: usize = host_stats.iter().map(|stat| stat.domains).sum();
    let pools: usize = host_stats.iter().map(|stat| stat.pools).sum();
    let volumes: usize = host_stats.iter().map(|stat| stat.total_volumes).sum();
    let referenced_volumes: usize = host_stats.iter().map(|stat| stat.referenced_volumes).sum();
    let unreferenced_volumes: usize = host_stats
        .iter()
        .map(|stat| stat.unreferenced_volumes)
        .sum();
    let empty_pools: usize = host_stats.iter().map(|stat| stat.empty_pools).sum();
    let total_storage_gb: f64 = host_stats.iter().map(|stat| stat.storage_gb).sum();

    // Calculate overall utilization
    let overall_utilization = if volumes > 0 {
        (referenced_volumes as f64 / volumes as f64) * 100.0
    } else {
        0.0
    };

    // Calculate potential savings
    let potential_savings_gb: f64 = host_stats
        .iter()
        .filter(|stat| stat.total_volumes > 0)
        .map(|stat| {
            let unreferenced_ratio = stat.unreferenced_volumes as f64 / stat.total_volumes as f64;
            stat.storage_gb * unreferenced_ratio
        })
        .sum();

    crate::types::SummaryTotals {
        hosts,
        domains,
        pools,
        volumes,
        referenced_volumes,
        unreferenced_volumes,
        empty_pools,
        total_storage_gb: (total_storage_gb * 100.0).round() / 100.0,
        overall_utilization_percent: (overall_utilization * 100.0).round() / 100.0,
        potential_savings_gb: (potential_savings_gb * 100.0).round() / 100.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DiskInfo, DomainInfo, StoragePoolInfo, VolumeInfo};
    use std::collections::HashSet;

    fn create_test_domains_data() -> DomainsData {
        let mut referenced_paths1 = HashSet::new();
        referenced_paths1.insert("/var/lib/libvirt/images/test-vm.qcow2".to_string());
        referenced_paths1.insert("/var/lib/libvirt/images/base-template.qcow2".to_string());
        referenced_paths1.insert("/var/lib/libvirt/images/ubuntu-base.qcow2".to_string());
        referenced_paths1.insert("/var/lib/libvirt/images/test-vm-data.raw".to_string());

        let mut referenced_paths2 = HashSet::new();
        referenced_paths2.insert("/var/lib/libvirt/images/simple-vm.qcow2".to_string());

        DomainsData {
            domains: vec![
                DomainInfo {
                    name: "test-vm".to_string(),
                    state: "running".to_string(),
                    disks: vec![
                        DiskInfo {
                            device: "disk".to_string(),
                            source: Some("/var/lib/libvirt/images/test-vm.qcow2".to_string()),
                            target: Some("vda".to_string()),
                            backing_stores: vec![
                                "/var/lib/libvirt/images/base-template.qcow2".to_string(),
                                "/var/lib/libvirt/images/ubuntu-base.qcow2".to_string(),
                            ],
                            all_paths: vec![
                                "/var/lib/libvirt/images/test-vm.qcow2".to_string(),
                                "/var/lib/libvirt/images/base-template.qcow2".to_string(),
                                "/var/lib/libvirt/images/ubuntu-base.qcow2".to_string(),
                            ],
                            error: None,
                        },
                        DiskInfo {
                            device: "disk".to_string(),
                            source: Some("/var/lib/libvirt/images/test-vm-data.raw".to_string()),
                            target: Some("vdb".to_string()),
                            backing_stores: vec![],
                            all_paths: vec!["/var/lib/libvirt/images/test-vm-data.raw".to_string()],
                            error: None,
                        },
                    ],
                    referenced_paths: referenced_paths1,
                    error: None,
                },
                DomainInfo {
                    name: "simple-vm".to_string(),
                    state: "shutoff".to_string(),
                    disks: vec![DiskInfo {
                        device: "disk".to_string(),
                        source: Some("/var/lib/libvirt/images/simple-vm.qcow2".to_string()),
                        target: Some("vda".to_string()),
                        backing_stores: vec![],
                        all_paths: vec!["/var/lib/libvirt/images/simple-vm.qcow2".to_string()],
                        error: None,
                    }],
                    referenced_paths: referenced_paths2,
                    error: None,
                },
                DomainInfo {
                    name: "no-disk-vm".to_string(),
                    state: "shutoff".to_string(),
                    disks: vec![],
                    referenced_paths: HashSet::new(),
                    error: None,
                },
            ],
            error: None,
        }
    }

    fn create_test_pools_data() -> StoragePoolsData {
        StoragePoolsData {
            pools: vec![
                StoragePoolInfo {
                    name: "default".to_string(),
                    state: "active".to_string(),
                    volumes: vec![
                        VolumeInfo {
                            name: "test-vm.qcow2".to_string(),
                            path: "/var/lib/libvirt/images/test-vm.qcow2".to_string(),
                            size_gb: 20.0,
                            atime: None,
                            mtime: None,
                            pool: None,
                            error: None,
                        },
                        VolumeInfo {
                            name: "simple-vm.qcow2".to_string(),
                            path: "/var/lib/libvirt/images/simple-vm.qcow2".to_string(),
                            size_gb: 10.0,
                            atime: None,
                            mtime: None,
                            pool: None,
                            error: None,
                        },
                        VolumeInfo {
                            name: "unused-vm.qcow2".to_string(),
                            path: "/var/lib/libvirt/images/unused-vm.qcow2".to_string(),
                            size_gb: 15.0,
                            atime: None,
                            mtime: None,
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
                    volumes: vec![
                        VolumeInfo {
                            name: "base-template.qcow2".to_string(),
                            path: "/var/lib/libvirt/images/base-template.qcow2".to_string(),
                            size_gb: 5.0,
                            atime: None,
                            mtime: None,
                            pool: None,
                            error: None,
                        },
                        VolumeInfo {
                            name: "ubuntu-base.qcow2".to_string(),
                            path: "/var/lib/libvirt/images/ubuntu-base.qcow2".to_string(),
                            size_gb: 3.0,
                            atime: None,
                            mtime: None,
                            pool: None,
                            error: None,
                        },
                    ],
                    volume_error: None,
                    error: None,
                },
                StoragePoolInfo {
                    name: "data".to_string(),
                    state: "active".to_string(),
                    volumes: vec![VolumeInfo {
                        name: "test-vm-data.raw".to_string(),
                        path: "/var/lib/libvirt/images/test-vm-data.raw".to_string(),
                        size_gb: 100.0,
                        atime: None,
                        mtime: None,
                        pool: None,
                        error: None,
                    }],
                    volume_error: None,
                    error: None,
                },
                StoragePoolInfo {
                    name: "empty-pool".to_string(),
                    state: "active".to_string(),
                    volumes: vec![],
                    volume_error: None,
                    error: None,
                },
            ],
            error: None,
        }
    }

    #[test]
    fn test_basic_analysis() {
        let domains_data = create_test_domains_data();
        let pools_data = create_test_pools_data();
        let hostname = "test-host";

        let analysis = analyze_storage_utilization(hostname, &domains_data, &pools_data);

        // Check basic structure
        assert_eq!(analysis.hostname, hostname);
        assert!(!analysis.domain_storage_mapping.is_empty());
        assert!(!analysis.utilized_pools.is_empty());
        assert!(!analysis.unreferenced_volumes.is_empty());
        assert!(!analysis.empty_pools.is_empty());
    }

    #[test]
    fn test_domain_storage_mapping() {
        let domains_data = create_test_domains_data();
        let pools_data = create_test_pools_data();

        let analysis = analyze_storage_utilization("test-host", &domains_data, &pools_data);
        let mapping = &analysis.domain_storage_mapping;

        // Check test-vm mapping
        let test_vm = &mapping["test-vm"];
        assert!(test_vm.pools.contains(&"default".to_string()));
        assert!(test_vm.pools.contains(&"templates".to_string()));
        assert!(test_vm.pools.contains(&"data".to_string()));
        assert_eq!(test_vm.volume_chains.len(), 2); // 2 disks

        // Check first disk (with backing stores)
        let chain1 = &test_vm.volume_chains[0];
        assert_eq!(chain1.primary_volume.pool, "default");
        assert_eq!(chain1.primary_volume.volume, "test-vm.qcow2");
        assert_eq!(chain1.backing_stores.len(), 2);

        // Check simple-vm mapping
        let simple_vm = &mapping["simple-vm"];
        assert!(simple_vm.pools.contains(&"default".to_string()));
        assert_eq!(simple_vm.volume_chains.len(), 1);

        // Check no-disk-vm mapping
        let no_disk_vm = &mapping["no-disk-vm"];
        assert_eq!(no_disk_vm.pools.len(), 0);
        assert_eq!(no_disk_vm.volume_chains.len(), 0);
    }

    #[test]
    fn test_utilized_pools() {
        let domains_data = create_test_domains_data();
        let pools_data = create_test_pools_data();

        let analysis = analyze_storage_utilization("test-host", &domains_data, &pools_data);
        let utilized = &analysis.utilized_pools;

        // Should have 3 utilized pools
        assert!(utilized.contains_key("default"));
        assert!(utilized.contains_key("templates"));
        assert!(utilized.contains_key("data"));

        // Empty pool should not be in utilized
        assert!(!utilized.contains_key("empty-pool"));

        // Check volume counts
        assert_eq!(utilized["default"].volumes.len(), 2); // test-vm.qcow2, simple-vm.qcow2
        assert_eq!(utilized["templates"].volumes.len(), 2); // both templates used
        assert_eq!(utilized["data"].volumes.len(), 1); // test-vm-data.raw
    }

    #[test]
    fn test_unreferenced_volumes() {
        let domains_data = create_test_domains_data();
        let pools_data = create_test_pools_data();

        let analysis = analyze_storage_utilization("test-host", &domains_data, &pools_data);
        let unreferenced = &analysis.unreferenced_volumes;

        // Should have unreferenced volumes in default pool
        assert!(unreferenced.contains_key("default"));
        assert_eq!(unreferenced["default"].len(), 1);
        assert_eq!(unreferenced["default"][0].name, "unused-vm.qcow2");

        // Templates and data pools should not have unreferenced volumes
        assert!(!unreferenced.contains_key("templates"));
        assert!(!unreferenced.contains_key("data"));
    }

    #[test]
    fn test_empty_pools() {
        let domains_data = create_test_domains_data();
        let pools_data = create_test_pools_data();

        let analysis = analyze_storage_utilization("test-host", &domains_data, &pools_data);
        let empty_pools = &analysis.empty_pools;

        // Should identify empty pool
        assert_eq!(empty_pools.len(), 1);
        assert_eq!(empty_pools[0].name, "empty-pool");
        assert_eq!(empty_pools[0].state, "active");
    }

    #[test]
    fn test_host_stats_calculation() {
        let domains_data = create_test_domains_data();
        let pools_data = create_test_pools_data();

        let analysis = analyze_storage_utilization("test-host", &domains_data, &pools_data);
        let stats = calculate_host_stats("test-host", &analysis, &pools_data);

        assert_eq!(stats.hostname, "test-host");
        assert_eq!(stats.domains, 3);
        assert_eq!(stats.pools, 4);
        assert_eq!(stats.total_volumes, 6); // 3 + 2 + 1 + 0
        assert_eq!(stats.referenced_volumes, 5); // 2 + 2 + 1
        assert_eq!(stats.unreferenced_volumes, 1);
        assert_eq!(stats.empty_pools, 1);
        assert_eq!(stats.storage_gb, 153.0); // 20+10+15+5+3+100
        assert!((stats.utilization_percent - 83.33).abs() < 0.01); // 5/6 * 100
    }
}
