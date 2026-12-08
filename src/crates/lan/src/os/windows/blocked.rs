//! Why a phone on this computer's network may not reach it: the network is
//! set to Public, or Windows Firewall lets this program in on none of the
//! profiles it is on (owner 2026-12-07). Read from the system, never changed.
use super::adapter_of;
use crate::Blocked;
use std::net::Ipv4Addr;
use windows::{
    core::{Interface, BSTR},
    Win32::{
        NetworkManagement::WindowsFirewall::{
            INetFwPolicy2, INetFwRule, NetFwPolicy2, NET_FW_ACTION_BLOCK, NET_FW_PROFILE2_DOMAIN,
            NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE_TYPE2, NET_FW_RULE_DIR_IN,
        },
        Networking::NetworkListManager::{
            INetworkListManager, NetworkListManager, NLM_NETWORK_CATEGORY,
            NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED, NLM_NETWORK_CATEGORY_PUBLIC,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
            },
            Ole::IEnumVARIANT,
            Variant::VARIANT,
        },
    },
};

/// What keeps a phone out when this computer listens on `ip`:`port`, if it
/// can be told; none when nothing does or it cannot be read.
pub(crate) fn blocked(ip: Ipv4Addr, port: u16) -> Option<Blocked> {
    unsafe {
        let started = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let found = read(ip, port).ok().flatten();
        if started {
            CoUninitialize();
        }
        found
    }
}

unsafe fn read(ip: Ipv4Addr, port: u16) -> windows::core::Result<Option<Blocked>> {
    let category = unsafe { category_of(ip)? };
    if category == Some(NLM_NETWORK_CATEGORY_PUBLIC) {
        return Ok(Some(Blocked::Public));
    }
    let profile = if category == Some(NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED) {
        NET_FW_PROFILE2_DOMAIN
    } else {
        NET_FW_PROFILE2_PRIVATE
    };
    let policy: INetFwPolicy2 = unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_ALL)? };
    if !unsafe { policy.get_FirewallEnabled(profile)? }.as_bool() {
        return Ok(None);
    }
    if unsafe { policy.get_BlockAllInboundTraffic(profile)? }.as_bool() {
        return Ok(Some(Blocked::Firewall));
    }
    Ok((!unsafe { let_in(&policy, profile, port)? }).then_some(Blocked::Firewall))
}

/// The category of the network the adapter holding `ip` is on.
unsafe fn category_of(ip: Ipv4Addr) -> windows::core::Result<Option<NLM_NETWORK_CATEGORY>> {
    let Some(adapter) = adapter_of(ip) else {
        return Ok(None);
    };
    let adapter = adapter.trim_matches(['{', '}']).to_ascii_uppercase();
    let list: INetworkListManager =
        unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL)? };
    let connections = unsafe { list.GetNetworkConnections()? };
    loop {
        let mut next = [None];
        let mut fetched = 0;
        unsafe { connections.Next(&mut next, Some(&mut fetched))? };
        let Some(connection) = next[0].take().filter(|_| fetched == 1) else {
            return Ok(None);
        };
        if format!("{:?}", unsafe { connection.GetAdapterId()? }) == adapter {
            return Ok(Some(unsafe { connection.GetNetwork()?.GetCategory()? }));
        }
    }
}

/// Whether an enabled inbound rule for `profile` lets this program in, or
/// any program on `port`, and none of this program's blocks it (a block wins).
unsafe fn let_in(
    policy: &INetFwPolicy2,
    profile: NET_FW_PROFILE_TYPE2,
    port: u16,
) -> windows::core::Result<bool> {
    let program = std::env::current_exe()
        .map(|path| path.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let port = port.to_string();
    let rules: IEnumVARIANT = unsafe { policy.Rules()?._NewEnum()? }.cast()?;
    let mut allowed = false;
    loop {
        let mut next = [VARIANT::default()];
        let mut fetched = 0;
        if unsafe { rules.Next(&mut next, &mut fetched) }.is_err() || fetched == 0 {
            return Ok(allowed);
        }
        let Ok(rule) =
            windows::core::IUnknown::try_from(&next[0]).and_then(|r| r.cast::<INetFwRule>())
        else {
            continue;
        };
        let applies = unsafe {
            rule.Enabled()?.as_bool()
                && rule.Direction()? == NET_FW_RULE_DIR_IN
                && rule.Profiles()? & profile.0 != 0
        };
        if !applies {
            continue;
        }
        let application = unsafe { rule.ApplicationName() }.unwrap_or_else(|_| BSTR::new());
        let application = application.to_string().to_lowercase();
        let ours = !program.is_empty() && application == program;
        let ports = unsafe { rule.LocalPorts() }
            .map(|p| p.to_string())
            .unwrap_or_default();
        let any_program_here = application.is_empty() && ports.split(',').any(|p| p.trim() == port);
        if ours && unsafe { rule.Action()? } == NET_FW_ACTION_BLOCK {
            return Ok(false);
        }
        allowed |= (ours || any_program_here) && unsafe { rule.Action()? } != NET_FW_ACTION_BLOCK;
    }
}
