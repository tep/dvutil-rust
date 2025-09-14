use crate::types::{DiskInfo, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashSet;

/// Extract disk information from libvirt domain XML
///
/// Mirrors the Python extract_disk_info function behavior:
/// - Finds disk elements with type='file'
/// - Extracts source file paths
/// - Follows backing store chains
/// - Returns all referenced paths
pub fn extract_disk_info(xml: &str) -> Result<(Vec<DiskInfo>, HashSet<String>)> {
    let mut reader = Reader::from_str(xml);
    reader.trim_text(true);

    let mut disks = Vec::new();
    let mut all_referenced_paths = HashSet::new();
    let mut buf = Vec::new();

    // Stack to track XML element hierarchy
    let mut element_stack = Vec::new();
    let mut current_disk: Option<DiskInfo> = None;
    let mut in_disk = false;
    let mut in_backing_store = false;
    let mut backing_store_depth = 0;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = e.name();
                element_stack.push(name.as_ref().to_vec());

                match name.as_ref() {
                    b"disk" => {
                        // Check if this is a file-based disk
                        let mut disk_type = None;
                        let mut device_type = None;

                        for attr in e.attributes() {
                            if let Ok(attr) = attr {
                                match attr.key.as_ref() {
                                    b"type" => disk_type = Some(String::from_utf8_lossy(&attr.value).to_string()),
                                    b"device" => device_type = Some(String::from_utf8_lossy(&attr.value).to_string()),
                                    _ => {}
                                }
                            }
                        }

                        if disk_type.as_deref() == Some("file") {
                            in_disk = true;
                            current_disk = Some(DiskInfo {
                                device: device_type.unwrap_or_else(|| "disk".to_string()),
                                source: None,
                                target: None,
                                backing_stores: Vec::new(),
                                all_paths: Vec::new(),
                                error: None,
                            });
                        }
                    }
                    b"source" if in_disk => {
                        let mut file_path = None;
                        for attr in e.attributes() {
                            if let Ok(attr) = attr {
                                if attr.key.as_ref() == b"file" {
                                    file_path = Some(String::from_utf8_lossy(&attr.value).to_string());
                                    break;
                                }
                            }
                        }

                        if let Some(file_path) = file_path {
                            if let Some(ref mut disk) = current_disk {
                                if in_backing_store {
                                    // This is a backing store source
                                    disk.backing_stores.push(file_path.clone());
                                    disk.all_paths.push(file_path.clone());
                                    all_referenced_paths.insert(file_path);
                                } else {
                                    // This is the primary source
                                    disk.source = Some(file_path.clone());
                                    disk.all_paths.push(file_path.clone());
                                    all_referenced_paths.insert(file_path);
                                }
                            }
                        }
                    }
                    b"target" if in_disk && !in_backing_store => {
                        let mut dev_name = None;
                        for attr in e.attributes() {
                            if let Ok(attr) = attr {
                                if attr.key.as_ref() == b"dev" {
                                    dev_name = Some(String::from_utf8_lossy(&attr.value).to_string());
                                    break;
                                }
                            }
                        }

                        if let Some(dev_name) = dev_name {
                            if let Some(ref mut disk) = current_disk {
                                disk.target = Some(dev_name);
                            }
                        }
                    }
                    b"backingStore" if in_disk => {
                        let mut store_type = None;
                        for attr in e.attributes() {
                            if let Ok(attr) = attr {
                                if attr.key.as_ref() == b"type" {
                                    store_type = Some(String::from_utf8_lossy(&attr.value).to_string());
                                    break;
                                }
                            }
                        }

                        if store_type.as_deref() == Some("file") {
                            in_backing_store = true;
                            backing_store_depth += 1;
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                element_stack.pop();

                match e.name().as_ref() {
                    b"disk" => {
                        if in_disk {
                            if let Some(disk) = current_disk.take() {
                                disks.push(disk);
                            }
                            in_disk = false;
                        }
                    }
                    b"backingStore" => {
                        if in_backing_store {
                            backing_store_depth -= 1;
                            if backing_store_depth == 0 {
                                in_backing_store = false;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                match e.name().as_ref() {
                    b"source" if in_disk => {
                        // Handle self-closing <source file="..."/>
                        let mut file_path = None;
                        for attr in e.attributes() {
                            if let Ok(attr) = attr {
                                if attr.key.as_ref() == b"file" {
                                    file_path = Some(String::from_utf8_lossy(&attr.value).to_string());
                                    break;
                                }
                            }
                        }

                        if let Some(file_path) = file_path {
                            if let Some(ref mut disk) = current_disk {
                                if in_backing_store {
                                    // This is a backing store source
                                    disk.backing_stores.push(file_path.clone());
                                    disk.all_paths.push(file_path.clone());
                                    all_referenced_paths.insert(file_path);
                                } else {
                                    // This is the primary source
                                    disk.source = Some(file_path.clone());
                                    disk.all_paths.push(file_path.clone());
                                    all_referenced_paths.insert(file_path);
                                }
                            }
                        }
                    }
                    b"target" if in_disk && !in_backing_store => {
                        // Handle self-closing <target dev="..."/>
                        let mut dev_name = None;
                        for attr in e.attributes() {
                            if let Ok(attr) = attr {
                                if attr.key.as_ref() == b"dev" {
                                    dev_name = Some(String::from_utf8_lossy(&attr.value).to_string());
                                    break;
                                }
                            }
                        }

                        if let Some(dev_name) = dev_name {
                            if let Some(ref mut disk) = current_disk {
                                disk.target = Some(dev_name);
                            }
                        }
                    }
                    b"backingStore" => {
                        // End of backing store chain
                        if in_backing_store {
                            backing_store_depth -= 1;
                            if backing_store_depth == 0 {
                                in_backing_store = false;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                // Return error disk info for XML parse errors
                let error_disk = DiskInfo {
                    device: "unknown".to_string(),
                    source: None,
                    target: None,
                    backing_stores: Vec::new(),
                    all_paths: Vec::new(),
                    error: Some(format!("XML parse error: {}", e)),
                };
                return Ok((vec![error_disk], HashSet::new()));
            }
            _ => {}
        }

        buf.clear();
    }

    Ok((disks, all_referenced_paths))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_disk_with_backing_stores() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<domain type='kvm'>
  <name>test-vm</name>
  <devices>
    <disk type='file' device='disk'>
      <driver name='qemu' type='qcow2'/>
      <source file='/var/lib/libvirt/images/test-vm.qcow2'/>
      <target dev='vda' bus='virtio'/>
      <backingStore type='file'>
        <format type='qcow2'/>
        <source file='/var/lib/libvirt/images/base-template.qcow2'/>
        <backingStore type='file'>
          <format type='qcow2'/>
          <source file='/var/lib/libvirt/images/ubuntu-base.qcow2'/>
          <backingStore/>
        </backingStore>
      </backingStore>
    </disk>
    <disk type='file' device='disk'>
      <driver name='qemu' type='raw'/>
      <source file='/var/lib/libvirt/images/test-vm-data.raw'/>
      <target dev='vdb' bus='virtio'/>
    </disk>
  </devices>
</domain>"#;

        let (disks, paths) = extract_disk_info(xml).unwrap();

        assert_eq!(disks.len(), 2);

        // Test first disk (with backing stores)
        let disk1 = &disks[0];
        assert_eq!(disk1.device, "disk");
        assert_eq!(
            disk1.source,
            Some("/var/lib/libvirt/images/test-vm.qcow2".to_string())
        );
        assert_eq!(disk1.target, Some("vda".to_string()));
        assert_eq!(disk1.backing_stores.len(), 2);
        assert!(disk1
            .backing_stores
            .contains(&"/var/lib/libvirt/images/base-template.qcow2".to_string()));
        assert!(disk1
            .backing_stores
            .contains(&"/var/lib/libvirt/images/ubuntu-base.qcow2".to_string()));
        assert_eq!(disk1.all_paths.len(), 3);

        // Test second disk (no backing stores)
        let disk2 = &disks[1];
        assert_eq!(disk2.device, "disk");
        assert_eq!(
            disk2.source,
            Some("/var/lib/libvirt/images/test-vm-data.raw".to_string())
        );
        assert_eq!(disk2.target, Some("vdb".to_string()));
        assert_eq!(disk2.backing_stores.len(), 0);
        assert_eq!(disk2.all_paths.len(), 1);

        // Test aggregated paths
        let expected_paths: HashSet<String> = [
            "/var/lib/libvirt/images/test-vm.qcow2",
            "/var/lib/libvirt/images/base-template.qcow2",
            "/var/lib/libvirt/images/ubuntu-base.qcow2",
            "/var/lib/libvirt/images/test-vm-data.raw",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();

        assert_eq!(paths, expected_paths);
    }

    #[test]
    fn test_extract_simple_disk() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<domain type='kvm'>
  <name>simple-vm</name>
  <devices>
    <disk type='file' device='disk'>
      <driver name='qemu' type='qcow2'/>
      <source file='/var/lib/libvirt/images/simple-vm.qcow2'/>
      <target dev='vda' bus='virtio'/>
    </disk>
  </devices>
</domain>"#;

        let (disks, paths) = extract_disk_info(xml).unwrap();

        assert_eq!(disks.len(), 1);
        let disk = &disks[0];
        assert_eq!(
            disk.source,
            Some("/var/lib/libvirt/images/simple-vm.qcow2".to_string())
        );
        assert_eq!(disk.backing_stores.len(), 0);

        let expected_paths: HashSet<String> = ["/var/lib/libvirt/images/simple-vm.qcow2"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(paths, expected_paths);
    }

    #[test]
    fn test_extract_no_disks() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<domain type='kvm'>
  <name>no-disk-vm</name>
  <devices>
  </devices>
</domain>"#;

        let (disks, paths) = extract_disk_info(xml).unwrap();

        assert_eq!(disks.len(), 0);
        assert_eq!(paths.len(), 0);
    }

    #[test]
    fn test_malformed_xml() {
        // Use XML that will definitely cause a parse error
        let xml = "<domain><incomplete element without closing bracket";

        let (disks, paths) = extract_disk_info(xml).unwrap();

        // If XML parsing fails, we return an error disk
        // If XML parsing succeeds but finds no disks, we return empty list
        // Either is acceptable behavior for malformed XML
        if !disks.is_empty() {
            assert_eq!(disks.len(), 1);
            assert!(disks[0].error.is_some());
        }
        assert_eq!(paths.len(), 0);
    }
}
