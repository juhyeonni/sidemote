use std::net::{IpAddr, Ipv4Addr};

use system_configuration::core_foundation::array::CFArray;
use system_configuration::core_foundation::base::{CFType, TCFType};
use system_configuration::core_foundation::dictionary::CFDictionary;
use system_configuration::core_foundation::propertylist::CFPropertyList;
use system_configuration::core_foundation::string::CFString;
use system_configuration::dynamic_store::SCDynamicStoreBuilder;

use crate::store;

/// The Wi-Fi or Ethernet address. VPN interfaces are left out on purpose.
pub fn local_address() -> Option<Ipv4Addr> {
    let mut found: Vec<_> = if_addrs::get_if_addrs()
        .ok()?
        .into_iter()
        .filter(|i| i.name.starts_with("en") && !i.is_link_local())
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) => Some((i.name, ip)),
            IpAddr::V6(_) => None,
        })
        .collect();
    found.sort();
    found.first().map(|(_, ip)| *ip)
}

/// macOS tells networks apart by the address and hardware address of the router. A network with
/// the same name or address range elsewhere has a different signature.
pub fn signature(address: Ipv4Addr) -> Option<String> {
    let store = SCDynamicStoreBuilder::new("phone-trackpad").build()?;
    let keys = store.get_keys("State:/Network/Service/[^/]+/IPv4")?;
    keys.iter().find_map(|key| {
        let service = store
            .get(key.clone())?
            .downcast_into::<CFDictionary>()
            .map(|d| unsafe {
                CFDictionary::<CFString, CFType>::wrap_under_get_rule(d.as_concrete_TypeRef())
            })?;
        if !has_address(&service, address) {
            return None;
        }
        let signature = service
            .find(CFString::from_static_string("NetworkSignature"))?
            .downcast::<CFString>()?
            .to_string();
        signature
            .contains("RouterHardwareAddress")
            .then_some(signature)
    })
}

fn has_address(service: &CFDictionary<CFString, CFType>, address: Ipv4Addr) -> bool {
    let Some(list) = service
        .find(CFString::from_static_string("Addresses"))
        .and_then(|list| list.downcast::<CFArray>())
    else {
        return false;
    };
    list.iter().any(|item| {
        let item = unsafe { CFPropertyList::wrap_under_get_rule(*item) };
        item.downcast_into::<CFString>()
            .is_some_and(|text| text == address.to_string().as_str())
    })
}

/// Whether a connection that arrived at this address may be answered at all.
pub fn is_allowed(address: IpAddr) -> bool {
    match address {
        address if address.is_loopback() => true,
        IpAddr::V4(address) => {
            Some(address) == local_address()
                && signature(address).is_some_and(|s| store::networks().contains(&s))
        }
        IpAddr::V6(_) => false,
    }
}
