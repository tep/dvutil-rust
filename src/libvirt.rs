use crate::types::{
    ConnectionState, DomainInfo, DomainsData, DvutilError, Result, StoragePoolInfo,
    StoragePoolsData, VolumeInfo,
};
use crate::xml_parser::extract_disk_info;
use chrono::{DateTime, TimeZone, Utc};
use std::collections::HashSet;
use virt::{connect::Connect, domain::Domain, storage_pool::StoragePool, storage_vol::StorageVol};

/// Represents a connection to a libvirt host
///
/// This struct mirrors the Python Host class functionality:
/// - Manages persistent connections to libvirt hosts
/// - Handles both local (qemu:///system) and remote (qemu+ssh://host/system) connections
/// - Provides methods for listing domains and storage pools
pub struct LibvirtHost {
    pub hostname: String,
    pub uri: String,
    pub connection: Option<Connect>,
    pub state: ConnectionState,
}

impl LibvirtHost {
    /// Create a new LibvirtHost instance
    ///
    /// If hostname is None, creates a local connection (qemu:///system)
    /// Otherwise creates a remote SSH connection (qemu+ssh://hostname/system)
    pub fn new(hostname: Option<String>) -> Self {
        let hostname = hostname.unwrap_or_else(|| "localhost".to_string());
        let uri = if hostname == "localhost" {
            "qemu:///system".to_string()
        } else {
            format!("qemu+ssh://{}/system", hostname)
        };

        LibvirtHost {
            hostname,
            uri,
            connection: None,
            state: ConnectionState::Disconnected,
        }
    }

    /// Establish connection to the libvirt host
    pub async fn connect(&mut self) -> Result<()> {
        log::debug!("Attempting to connect to {}", self.uri);

        match Connect::open(Some(&self.uri)) {
            Ok(conn) => {
                self.connection = Some(conn);
                self.state = ConnectionState::Connected;
                log::info!("Successfully connected to {}", self.hostname);
                Ok(())
            }
            Err(e) => {
                self.state = ConnectionState::Failed;
                let error_msg = format!("Failed to connect to {}: {}", self.hostname, e);
                log::error!("{}", error_msg);
                Err(DvutilError::LibVirtConnection(error_msg))
            }
        }
    }

    /// Close connection to the libvirt host
    pub fn disconnect(&mut self) {
        if let Some(conn) = self.connection.take() {
            // The Connect struct automatically closes on drop
            drop(conn);
        }
        self.state = ConnectionState::Disconnected;
        log::debug!("Disconnected from {}", self.hostname);
    }

    /// Check if currently connected
    pub fn is_connected(&self) -> bool {
        self.state == ConnectionState::Connected && self.connection.is_some()
    }

    /// Ensure we have an active connection
    pub async fn ensure_connected(&mut self) -> Result<()> {
        if !self.is_connected() {
            self.connect().await?;
        }
        Ok(())
    }

    /// List all domains on this host and return structured data
    ///
    /// Mirrors the Python list_domains method behavior
    pub async fn list_domains(&mut self) -> DomainsData {
        if let Err(e) = self.ensure_connected().await {
            return DomainsData {
                domains: Vec::new(),
                error: Some(format!("Failed to connect to {}: {}", self.hostname, e)),
            };
        }

        let conn = match &self.connection {
            Some(conn) => conn,
            None => {
                return DomainsData {
                    domains: Vec::new(),
                    error: Some(format!("No connection to {}", self.hostname)),
                };
            }
        };

        let domains = match conn.list_all_domains(0) {
            Ok(domains) => domains,
            Err(e) => {
                return DomainsData {
                    domains: Vec::new(),
                    error: Some(format!("Error listing domains on {}: {}", self.hostname, e)),
                };
            }
        };

        let mut domain_list = Vec::new();

        for domain in domains {
            let domain_info = match self.process_domain(domain).await {
                Ok(info) => info,
                Err(e) => DomainInfo {
                    name: "unknown".to_string(),
                    state: "error".to_string(),
                    disks: Vec::new(),
                    referenced_paths: HashSet::new(),
                    error: Some(e.to_string()),
                },
            };
            domain_list.push(domain_info);
        }

        DomainsData {
            domains: domain_list,
            error: None,
        }
    }

    /// Process a single domain and extract its information
    async fn process_domain(&self, domain: Domain) -> Result<DomainInfo> {
        let name = domain.get_name().map_err(|e| {
            DvutilError::LibVirtConnection(format!("Failed to get domain name: {}", e))
        })?;

        // Get domain state
        let state = match domain.get_state() {
            Ok((state_code, _)) => self.state_code_to_string(state_code),
            Err(_) => "unknown".to_string(),
        };

        // Get domain XML to extract disk information
        let xml_desc = domain.get_xml_desc(0).map_err(|e| {
            DvutilError::LibVirtConnection(format!("Could not get domain XML: {}", e))
        })?;

        let (disks, referenced_paths) = extract_disk_info(&xml_desc)?;

        Ok(DomainInfo {
            name,
            state,
            disks,
            referenced_paths,
            error: None,
        })
    }

    /// Convert libvirt domain state code to string
    fn state_code_to_string(&self, state: u32) -> String {
        match state {
            0 => "no state".to_string(),
            1 => "running".to_string(),
            2 => "blocked".to_string(),
            3 => "paused".to_string(),
            4 => "shutdown".to_string(),
            5 => "shutoff".to_string(),
            6 => "crashed".to_string(),
            _ => "unknown".to_string(),
        }
    }

    /// List all storage pools and their volumes on this host
    ///
    /// Mirrors the Python list_storage_pools method behavior
    pub async fn list_storage_pools(&mut self) -> StoragePoolsData {
        if let Err(e) = self.ensure_connected().await {
            return StoragePoolsData {
                pools: Vec::new(),
                error: Some(format!("Failed to connect to {}: {}", self.hostname, e)),
            };
        }

        let conn = match &self.connection {
            Some(conn) => conn,
            None => {
                return StoragePoolsData {
                    pools: Vec::new(),
                    error: Some(format!("No connection to {}", self.hostname)),
                };
            }
        };

        let pools = match conn.list_all_storage_pools(0) {
            Ok(pools) => pools,
            Err(e) => {
                return StoragePoolsData {
                    pools: Vec::new(),
                    error: Some(format!(
                        "Error listing storage pools on {}: {}",
                        self.hostname, e
                    )),
                };
            }
        };

        let mut pool_list = Vec::new();

        for pool in pools {
            let pool_info = match self.process_storage_pool(pool).await {
                Ok(info) => info,
                Err(e) => StoragePoolInfo {
                    name: "unknown".to_string(),
                    state: "error".to_string(),
                    volumes: Vec::new(),
                    volume_error: None,
                    error: Some(e.to_string()),
                },
            };
            pool_list.push(pool_info);
        }

        StoragePoolsData {
            pools: pool_list,
            error: None,
        }
    }

    /// Process a single storage pool and extract its information
    async fn process_storage_pool(&self, pool: StoragePool) -> Result<StoragePoolInfo> {
        let name = pool.get_name().map_err(|e| {
            DvutilError::LibVirtConnection(format!("Failed to get pool name: {}", e))
        })?;

        let is_active = pool.is_active().unwrap_or(false);
        let state = if is_active { "active" } else { "inactive" };

        let mut pool_data = StoragePoolInfo {
            name,
            state: state.to_string(),
            volumes: Vec::new(),
            volume_error: None,
            error: None,
        };

        if is_active {
            match pool.list_all_volumes(0) {
                Ok(volumes) => {
                    for volume in volumes {
                        match self.process_volume(volume).await {
                            Ok(volume_info) => pool_data.volumes.push(volume_info),
                            Err(e) => {
                                let error_volume = VolumeInfo {
                                    name: "unknown".to_string(),
                                    path: format!("Error: {}", e),
                                    size_gb: 0.0,
                                    atime: None,
                                    mtime: None,
                                    pool: None,
                                    error: Some(e.to_string()),
                                };
                                pool_data.volumes.push(error_volume);
                            }
                        }
                    }
                }
                Err(e) => {
                    pool_data.volume_error = Some(e.to_string());
                }
            }
        }

        Ok(pool_data)
    }

    /// Process a single volume and extract its information
    async fn process_volume(&self, volume: StorageVol) -> Result<VolumeInfo> {
        let name = volume.get_name().map_err(|e| {
            DvutilError::LibVirtConnection(format!("Failed to get volume name: {}", e))
        })?;

        let path = volume.get_path().map_err(|e| {
            DvutilError::LibVirtConnection(format!("Failed to get volume path: {}", e))
        })?;

        // Get volume info (capacity, allocation, etc.)
        let info = volume.get_info().map_err(|e| {
            DvutilError::LibVirtConnection(format!("Failed to get volume info: {}", e))
        })?;

        let size_gb = info.capacity as f64 / (1024.0 * 1024.0 * 1024.0);

        // Try to get timestamps from volume XML
        let (atime, mtime) = match volume.get_xml_desc(0) {
            Ok(xml_desc) => self.extract_volume_timestamps(&xml_desc),
            Err(_) => (None, None), // If we can't get XML, that's OK
        };

        Ok(VolumeInfo {
            name,
            path,
            size_gb: (size_gb * 100.0).round() / 100.0, // Round to 2 decimal places
            atime,
            mtime,
            pool: None, // Will be set later if needed
            error: None,
        })
    }

    /// Extract timestamps from volume XML description
    ///
    /// Looks for timestamps under volume/target/timestamps
    fn extract_volume_timestamps(
        &self,
        xml_desc: &str,
    ) -> (Option<DateTime<Utc>>, Option<DateTime<Utc>>) {
        use quick_xml::events::Event;
        use quick_xml::Reader;

        let mut reader = Reader::from_str(xml_desc);
        reader.trim_text(true);

        let mut atime = None;
        let mut mtime = None;
        let mut in_timestamps = false;
        let mut current_element = String::new();
        let mut buf = Vec::new();

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => match e.name().as_ref() {
                    b"timestamps" => in_timestamps = true,
                    b"atime" | b"mtime" if in_timestamps => {
                        current_element = String::from_utf8_lossy(e.name().as_ref()).to_string();
                    }
                    _ => {}
                },
                Ok(Event::End(ref e)) => {
                    match e.name().as_ref() {
                        b"timestamps" => in_timestamps = false,
                        _ => {}
                    }
                    current_element.clear();
                }
                Ok(Event::Text(e)) => {
                    if in_timestamps && !current_element.is_empty() {
                        if let Ok(timestamp_str) = e.unescape() {
                            if let Ok(timestamp) = timestamp_str.parse::<f64>() {
                                let dt = Utc.timestamp_opt(timestamp as i64, 0).single();
                                match current_element.as_str() {
                                    "atime" => atime = dt,
                                    "mtime" => mtime = dt,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => break, // If we can't parse XML, that's OK
                _ => {}
            }
            buf.clear();
        }

        (atime, mtime)
    }
}

impl Drop for LibvirtHost {
    fn drop(&mut self) {
        self.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_new_localhost() {
        let host = LibvirtHost::new(None);
        assert_eq!(host.hostname, "localhost");
        assert_eq!(host.uri, "qemu:///system");
        assert_eq!(host.state, ConnectionState::Disconnected);
    }

    #[tokio::test]
    async fn test_new_remote() {
        let host = LibvirtHost::new(Some("remote-host".to_string()));
        assert_eq!(host.hostname, "remote-host");
        assert_eq!(host.uri, "qemu+ssh://remote-host/system");
        assert_eq!(host.state, ConnectionState::Disconnected);
    }

    #[test]
    fn test_state_code_conversion() {
        let host = LibvirtHost::new(None);
        assert_eq!(host.state_code_to_string(0), "no state");
        assert_eq!(host.state_code_to_string(1), "running");
        assert_eq!(host.state_code_to_string(2), "blocked");
        assert_eq!(host.state_code_to_string(3), "paused");
        assert_eq!(host.state_code_to_string(4), "shutdown");
        assert_eq!(host.state_code_to_string(5), "shutoff");
        assert_eq!(host.state_code_to_string(6), "crashed");
        assert_eq!(host.state_code_to_string(99), "unknown");
    }
}
