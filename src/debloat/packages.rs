//! Apps from the Store, installed or waiting to be installed for new users.
use windows::{ApplicationModel::Package, Management::Deployment::*, core::HSTRING};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Found { pub full: String, pub family: String, pub name: String }

fn found(p: &Package) -> windows::core::Result<Found> { let i = p.Id()?; Ok(Found { full: i.FullName()?.to_string_lossy(), family: i.FamilyName()?.to_string_lossy(), name: i.Name()?.to_string_lossy() }) }

/// Everything a user has. Empty: the one who runs this.
pub fn of(sid: &str) -> Vec<Found> {
    let read = || -> windows::core::Result<Vec<Found>> { Ok(PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::from(sid))?.into_iter().filter_map(|p| found(&p).ok()).collect()) };
    read().unwrap_or_default()
}
pub fn fits(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.trim_matches('*').to_lowercase(), name.to_lowercase());
    match (pattern.starts_with('*'), pattern.ends_with('*')) { (true, true) => n.contains(&p), (true, false) => n.ends_with(&p), (false, true) => n.starts_with(&p), _ => n == p }
}

/// Apps for the page of installed programs: name to show, size, and whether Windows lets go of them.
pub struct Shown { pub found: Found, pub title: String, pub maker: String }
pub fn shown() -> Vec<Shown> {
    let read = || -> windows::core::Result<Vec<Shown>> {
        Ok(PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())?.into_iter().filter_map(|p| {
            if p.IsFramework().unwrap_or(true) || p.IsResourcePackage().unwrap_or(true) || p.SignatureKind().is_ok_and(|k| k == windows::ApplicationModel::PackageSignatureKind::System) { return None; }
            let title = p.DisplayName().ok()?.to_string_lossy();
            let f = found(&p).ok()?;
            (!title.is_empty() && !super::never::app(&f.name) && !super::never::last(&f.name)).then(|| Shown { found: f, title, maker: p.PublisherDisplayName().map(|s| s.to_string_lossy()).unwrap_or_default() })
        }).collect())
    };
    read().unwrap_or_default()
}

/// For the user who asks, without administrator rights.
pub fn remove_mine(full: &str) -> Result<(), String> { done(PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(full))).and_then(|o| o.join())) }
fn done(r: windows::core::Result<DeploymentResult>) -> Result<(), String> {
    let r = r.map_err(|e| e.message())?;
    match r.ExtendedErrorCode() { Ok(c) if c.is_err() => Err(r.ErrorText().map(|t| t.to_string_lossy()).unwrap_or_else(|_| c.message())), _ => Ok(()) }
}

/// For all users, and out of the store for new ones. Needs administrator rights.
pub fn remove_everywhere(f: &Found) -> Result<(), String> {
    if super::never::app(&f.name) { return Err("protected".into()); }
    let m = PackageManager::new().map_err(|e| e.message())?;
    let _ = m.DeprovisionPackageForAllUsersAsync(&HSTRING::from(&f.family)).and_then(|o| o.join());
    done(m.RemovePackageWithOptionsAsync(&HSTRING::from(&f.full), RemovalOptions::RemoveForAllUsers).and_then(|o| o.join()))
}
/// Works while Windows still has the files. Otherwise the Store has to fetch the app.
pub fn bring_back(family: &str) -> Result<(), String> {
    let m = PackageManager::new().map_err(|e| e.message())?;
    let none: windows::Foundation::Collections::IIterable<HSTRING> = Vec::<HSTRING>::new().into();
    done(m.RegisterPackageByFamilyNameAndOptionalPackagesAsync(&HSTRING::from(family), &none, DeploymentOptions::None, None, &none).and_then(|o| o.join()))
}
