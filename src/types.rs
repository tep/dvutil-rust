use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Represents a disk device in a domain configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskInfo {
    pub device: String,
    pub source: Option<String>,
    pub target: Option<String>,
    pub backing_stores: Vec<String>,
    pub all_paths: Vec<String>,
    pub error: Option<String>,
}

/// Represents a libvirt domain (virtual machine)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainInfo {
    pub name: String,
    pub state: String,
    pub disks: Vec<DiskInfo>,
    pub referenced_paths: HashSet<String>,
    pub error: Option<String>,
}

/// Represents a storage volume in a libvirt storage pool
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeInfo {
    pub name: String,
    pub path: String,
    pub size_gb: f64,
    pub atime: Option<DateTime<Utc>>,
    pub mtime: Option<DateTime<Utc>>,
    pub pool: Option<String>, // Added for JSON output format
    pub error: Option<String>,
}

/// Represents a libvirt storage pool
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoragePoolInfo {
    pub name: String,
    pub state: String,
    pub volumes: Vec<VolumeInfo>,
    pub volume_error: Option<String>,
    pub error: Option<String>,
}

/// Collection of domains from a host
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainsData {
    pub domains: Vec<DomainInfo>,
    pub error: Option<String>,
}

/// Collection of storage pools from a host
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoragePoolsData {
    pub pools: Vec<StoragePoolInfo>,
    pub error: Option<String>,
}

/// Volume chain representing primary volume and its backing stores
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeChain {
    pub primary_volume: VolumeReference,
    pub backing_stores: Vec<VolumeReference>,
}

/// Reference to a volume in a specific pool
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeReference {
    pub pool: String,
    pub volume: String,
}

/// Domain storage mapping for analysis results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainStorageMapping {
    pub pools: Vec<String>,
    pub volume_chains: Vec<VolumeChain>,
}

/// Utilized pool information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtilizedPool {
    pub state: String,
    pub volumes: Vec<VolumeInfo>,
}

/// Empty pool information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmptyPool {
    pub name: String,
    pub state: String,
}

/// Storage utilization analysis results for a single host
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageAnalysis {
    pub hostname: String,
    pub domain_storage_mapping: HashMap<String, DomainStorageMapping>,
    pub utilized_pools: HashMap<String, UtilizedPool>,
    pub unreferenced_volumes: HashMap<String, Vec<VolumeInfo>>,
    pub empty_pools: Vec<EmptyPool>,
}

/// JSON format for storage utilization report (filtered version)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonStorageReport {
    pub hostname: String,
    pub domain_storage_mapping: HashMap<String, JsonDomainMapping>,
    pub utilized_pools: HashMap<String, UtilizedPool>,
    pub unreferenced_volumes: Vec<VolumeInfo>, // Flattened list
    pub empty_pools: Vec<EmptyPool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_pool_error: Option<String>,
}

/// Domain mapping for JSON output (excludes pools field)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonDomainMapping {
    pub volume_chains: Vec<VolumeChain>,
}

/// Host statistics for summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostStats {
    pub hostname: String,
    pub domains: usize,
    pub pools: usize,
    pub total_volumes: usize,
    pub referenced_volumes: usize,
    pub unreferenced_volumes: usize,
    pub empty_pools: usize,
    pub storage_gb: f64,
    pub utilization_percent: f64,
}

/// Summary totals across all hosts
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryTotals {
    pub hosts: usize,
    pub domains: usize,
    pub pools: usize,
    pub volumes: usize,
    pub referenced_volumes: usize,
    pub unreferenced_volumes: usize,
    pub empty_pools: usize,
    pub total_storage_gb: f64,
    pub overall_utilization_percent: f64,
    pub potential_savings_gb: f64,
}

/// Complete utilization summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtilizationSummary {
    pub totals: SummaryTotals,
    pub hosts: Vec<HostStats>,
}

/// Analysis metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisMetadata {
    pub timestamp: DateTime<Utc>,
    pub source: String,
    pub hostnames: Vec<String>,
}

/// Complete JSON output structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonOutput {
    pub analysis_metadata: AnalysisMetadata,
    pub host_reports: Vec<JsonStorageReport>,
    pub summary: UtilizationSummary,
}

/// Configuration source priority
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigSource {
    CommandLine,
    ConfigFile,
    DefaultConnection,
}

impl std::fmt::Display for ConfigSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigSource::CommandLine => write!(f, "command line"),
            ConfigSource::ConfigFile => write!(f, "config file"),
            ConfigSource::DefaultConnection => write!(f, "default connection"),
        }
    }
}

/// Application configuration
#[derive(Debug, Clone)]
pub struct Config {
    pub hosts: Vec<Option<String>>, // None represents localhost
    pub source: ConfigSource,
    pub json_output: bool,
}

/// Libvirt connection state
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectionState {
    Disconnected,
    Connected,
    Failed,
}

/// Error types for the application
#[derive(thiserror::Error, Debug)]
pub enum DvutilError {
    #[error("LibVirt connection error: {0}")]
    LibVirtConnection(String),

    #[error("SSH connection error: {0}")]
    SshConnection(String),

    #[error("XML parsing error: {0}")]
    XmlParsing(String),

    #[error("Configuration error: {0}")]
    Configuration(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    JsonSerialization(#[from] serde_json::Error),

    #[error("Connection failed to hosts: {hosts:?}")]
    ConnectionFailure { hosts: Vec<String> },

    #[error("Analysis error: {0}")]
    Analysis(String),

    #[error("XML parsing error: {0}")]
    XmlError(#[from] quick_xml::Error),
}

pub type Result<T> = std::result::Result<T, DvutilError>;
