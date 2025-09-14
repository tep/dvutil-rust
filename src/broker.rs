use crate::libvirt::LibvirtHost;
use crate::types::{DomainsData, StoragePoolsData};
use std::collections::HashMap;

/// Manages multiple LibvirtHost connections
///
/// This struct mirrors the Python Broker class functionality:
/// - Manages multiple host connections keyed by hostname
/// - Provides methods for connecting to all hosts
/// - Collects data from all hosts in parallel
/// - Ensures proper cleanup of connections
pub struct HostBroker {
    hosts: HashMap<String, LibvirtHost>,
}

impl HostBroker {
    /// Create a new HostBroker instance
    pub fn new() -> Self {
        HostBroker {
            hosts: HashMap::new(),
        }
    }

    /// Add a host to the broker
    ///
    /// If hostname is None, represents a local connection
    pub fn add_host(&mut self, hostname: Option<String>) -> &mut LibvirtHost {
        let host_key = hostname.clone().unwrap_or_else(|| "localhost".to_string());

        if !self.hosts.contains_key(&host_key) {
            let host = LibvirtHost::new(hostname);
            self.hosts.insert(host_key.clone(), host);
        }

        self.hosts.get_mut(&host_key).unwrap()
    }

    /// Get a host by hostname, creating if it doesn't exist
    pub fn get_host(&mut self, hostname: Option<String>) -> &mut LibvirtHost {
        self.add_host(hostname)
    }

    /// Connect to all hosts and return the number of successful connections
    pub async fn connect_all(&mut self) -> usize {
        let mut success_count = 0;

        // Connect to hosts sequentially for better performance with small host counts
        for (_host_key, host) in self.hosts.iter_mut() {
            if host.connect().await.is_ok() {
                success_count += 1;
            }
        }

        success_count
    }

    /// Disconnect from all hosts
    pub fn disconnect_all(&mut self) {
        for host in self.hosts.values_mut() {
            host.disconnect();
        }
    }

    /// Get domains from all hosts and return aggregated data
    pub async fn get_all_domains(&mut self) -> HashMap<String, DomainsData> {
        let mut results = HashMap::new();

        // Process hosts sequentially for better performance with small host counts
        for (host_key, host) in self.hosts.iter_mut() {
            let domains_data = host.list_domains().await;
            results.insert(host_key.clone(), domains_data);
        }

        results
    }

    /// Get storage pools from all hosts and return aggregated data
    pub async fn get_all_storage_pools(&mut self) -> HashMap<String, StoragePoolsData> {
        let mut results = HashMap::new();

        // Process hosts sequentially for better performance with small host counts
        for (host_key, host) in self.hosts.iter_mut() {
            let pools_data = host.list_storage_pools().await;
            results.insert(host_key.clone(), pools_data);
        }

        results
    }

    /// Get all data (domains and storage pools) from all hosts
    pub async fn get_all_data(
        &mut self,
    ) -> (
        HashMap<String, DomainsData>,
        HashMap<String, StoragePoolsData>,
    ) {
        let mut domains_result = HashMap::new();
        let mut pools_result = HashMap::new();

        // Collect both domains and pools in a single pass per host for better performance
        for (host_key, host) in self.hosts.iter_mut() {
            let domains_data = host.list_domains().await;
            let pools_data = host.list_storage_pools().await;

            domains_result.insert(host_key.clone(), domains_data);
            pools_result.insert(host_key.clone(), pools_data);
        }

        (domains_result, pools_result)
    }

    /// Check for failed connections and return the list of failed hostnames
    pub fn get_failed_connections(&self) -> Vec<String> {
        self.hosts
            .values()
            .filter(|host| !host.is_connected())
            .map(|host| host.hostname.clone())
            .collect()
    }

    /// Get list of all hostnames in the broker
    pub fn get_hostnames(&self) -> Vec<String> {
        self.hosts.keys().cloned().collect()
    }

    /// Check if any hosts are connected
    pub fn has_connected_hosts(&self) -> bool {
        self.hosts.values().any(|host| host.is_connected())
    }

    /// Get the number of hosts in the broker
    pub fn host_count(&self) -> usize {
        self.hosts.len()
    }
}

impl Drop for HostBroker {
    /// Ensure all connections are closed when the broker is dropped
    fn drop(&mut self) {
        self.disconnect_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_new_broker() {
        let broker = HostBroker::new();
        assert_eq!(broker.host_count(), 0);
        assert!(!broker.has_connected_hosts());
    }

    #[tokio::test]
    async fn test_add_host() {
        let mut broker = HostBroker::new();

        // Add localhost
        broker.add_host(None);
        assert_eq!(broker.host_count(), 1);
        assert!(broker.get_hostnames().contains(&"localhost".to_string()));

        // Add remote host
        broker.add_host(Some("remote-host".to_string()));
        assert_eq!(broker.host_count(), 2);
        assert!(broker.get_hostnames().contains(&"remote-host".to_string()));

        // Adding same host again shouldn't create duplicate
        broker.add_host(None);
        assert_eq!(broker.host_count(), 2);
    }

    #[tokio::test]
    async fn test_get_host() {
        let mut broker = HostBroker::new();

        // Get host creates it if it doesn't exist
        let host = broker.get_host(Some("test-host".to_string()));
        assert_eq!(host.hostname, "test-host");
        assert_eq!(broker.host_count(), 1);

        // Getting same host returns existing one
        let host2 = broker.get_host(Some("test-host".to_string()));
        assert_eq!(host2.hostname, "test-host");
        assert_eq!(broker.host_count(), 1);
    }

    #[tokio::test]
    async fn test_failed_connections() {
        let mut broker = HostBroker::new();

        // Add some hosts (they won't be connected)
        broker.add_host(None);
        broker.add_host(Some("nonexistent-host".to_string()));

        // All hosts should be in failed connections since they're not connected
        let failed = broker.get_failed_connections();
        assert_eq!(failed.len(), 2);
        assert!(failed.contains(&"localhost".to_string()));
        assert!(failed.contains(&"nonexistent-host".to_string()));
    }
}
