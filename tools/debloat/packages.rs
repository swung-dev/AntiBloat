//! Store apps: installed and provisioned packages.
use windows::{ApplicationModel::Package, Management::Deployment::*, core::HSTRING};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Found { pub full: String, pub family: String, pub name: String, /** New accounts get it as well. Only known with administrator rights */ #[serde(default)] pub new: bool }

fn found(p: &Package) -> windows::core::Result<Found> { let i = p.Id()?; Ok(Found { full: i.FullName()?.to_string_lossy(), family: i.FamilyName()?.to_string_lossy(), name: i.Name()?.to_string_lossy(), new: false }) }

/// `whom`: empty means the current user
pub fn of(sid: &str) -> Vec<Found> {
    let read = || -> windows::core::Result<Vec<Found>> { Ok(PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::from(sid))?.into_iter().filter_map(|p| found(&p).ok()).collect()) };
    read().unwrap_or_default()
}
/// Families that Windows installs for every new account
pub fn for_new_ones() -> Vec<String> { let read = || -> windows::core::Result<Vec<String>> { Ok(PackageManager::new()?.FindProvisionedPackages()?.into_iter().filter_map(|p| Some(p.Id().ok()?.FamilyName().ok()?.to_string_lossy())).collect()) }; read().unwrap_or_default() }
pub fn fits(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.trim_matches('*').to_lowercase(), name.to_lowercase());
    match (pattern.starts_with('*'), pattern.ends_with('*')) { (true, true) => n.contains(&p), (true, false) => n.ends_with(&p), (false, true) => n.starts_with(&p), _ => n == p }
}

/// Name, size, and whether Windows allows removing it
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

/// For the current user, no elevation
pub fn remove_mine(full: &str) -> Result<(), String> { done(PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(full))).and_then(|o| o.join())) }
fn done(r: windows::core::Result<DeploymentResult>) -> Result<(), String> {
    let r = r.map_err(|e| e.message())?;
    match r.ExtendedErrorCode() { Ok(c) if c.is_err() => Err(r.ErrorText().map(|t| t.to_string_lossy()).unwrap_or_else(|_| c.message())), _ => Ok(()) }
}

/// For all users including provisioning. Needs elevation.
pub fn remove_everywhere(f: &Found) -> Result<(), String> {
    if super::never::app(&f.name) { return Err(super::steps::NEVER.into()); }
    if crate::DRY { return Err("not in a test".into()); }
    let m = PackageManager::new().map_err(|e| e.message())?;
    let _ = m.DeprovisionPackageForAllUsersAsync(&HSTRING::from(&f.family)).and_then(|o| o.join());
    done(m.RemovePackageWithOptionsAsync(&HSTRING::from(&f.full), RemovalOptions::RemoveForAllUsers).and_then(|o| o.join()))
}
/// Works while Windows still has the package staged, otherwise the Store must download it. For the account this program runs under.
pub fn bring_back(family: &str) -> Result<(), String> {
    if crate::DRY { return Err("not in a test".into()); }
    let m = PackageManager::new().map_err(|e| e.message())?;
    let none: windows::Foundation::Collections::IIterable<HSTRING> = Vec::<HSTRING>::new().into();
    done(m.RegisterPackageByFamilyNameAndOptionalPackagesAsync(&HSTRING::from(family), &none, DeploymentOptions::None, None, &none).and_then(|o| o.join()))
}
/// Also for accounts that are made later, as it was before
pub fn give_new_ones(family: &str) { if let Err(e) = PackageManager::new().and_then(|m| m.ProvisionPackageForAllUsersAsync(&HSTRING::from(family))).and_then(|o| o.join()) { crate::log(&format!("not for new accounts: {family}, {}", e.message())); } }
pub const STORE: &str = "Microsoft.WindowsStore";
/// The same without administrator rights, for the one who asked. The Store itself is fetched again by Windows. `Ok`: what to say about it
pub fn fetch(family: &str) -> Result<String, String> {
    let name = family.split('_').next().unwrap_or(family);
    if bring_back(family).is_ok() { return Ok(format!("{name}: here again")); }
    if name != STORE || crate::DRY { return Err("Windows has no copy of it any more".into()); }
    super::special::run(&crate::sys::system("wsreset.exe"), "-i").map(|_| "Windows downloads the Microsoft Store again. That takes a few minutes".into())
}
