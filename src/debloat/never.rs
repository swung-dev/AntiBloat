//! What AntiBloat never touches. The tests hold the catalogue against it, and the engine asks again before each step.

/// Updates, Store, sign-in, protection, network, sound, and what keeps a PC running.
pub const SERVICES: &[&str] = &[
    "wuauserv", "UsoSvc", "WaaSMedicSvc", "BITS", "DoSvc", "TrustedInstaller", "msiserver", "CryptSvc", "AppXSvc", "ClipSVC", "LicenseManager", "InstallService", "StateRepository", "AppReadiness", "camsvc",
    "wlidsvc", "TokenBroker", "VaultSvc", "NgcSvc", "NgcCtnrSvc", "KeyIso", "SamSs", "Netlogon", "ProfSvc", "UserManager", "gpsvc", "WbioSrvc",
    "WinDefend", "WdNisSvc", "Sense", "SecurityHealthService", "wscsvc", "mpssvc", "BFE", "webthreatdefsvc",
    "RpcSs", "RpcEptMapper", "DcomLaunch", "LSM", "Schedule", "EventLog", "EventSystem", "PlugPlay", "Power", "Winmgmt", "SystemEventsBroker", "TimeBrokerSvc", "BrokerInfrastructure", "CoreMessagingRegistrar", "Themes", "FontCache", "W32Time", "sppsvc",
    "Dhcp", "Dnscache", "nsi", "NlaSvc", "netprofm", "WlanSvc", "Wcmsvc", "LanmanWorkstation", "WinHttpAutoProxySvc", "bthserv", "BTAGService", "DeviceAssociationService",
    "Audiosrv", "AudioEndpointBuilder", "DispBrokerDesktopSvc", "hidserv", "TabletInputService", "TextInputManagementService", "vgc", "EasyAntiCheat", "BEService", "GamingServices", "GamingServicesNet",
];

/// Beginnings of package names.
pub const APPS: &[&str] = &[
    "Microsoft.StorePurchaseApp", "Microsoft.DesktopAppInstaller", "Microsoft.Services.Store", "Microsoft.SecHealthUI", "Microsoft.VCLibs", "Microsoft.UI.Xaml", "Microsoft.NET.Native", "Microsoft.WindowsAppRuntime", "MicrosoftCorporationII.WinAppRuntime",
    "Microsoft.HEIFImageExtension", "Microsoft.HEVCVideoExtension", "Microsoft.AV1VideoExtension", "Microsoft.VP9VideoExtensions", "Microsoft.WebMediaExtensions", "Microsoft.WebpImageExtension", "Microsoft.RawImageExtension", "Microsoft.MPEG2VideoExtension", "Microsoft.AVCEncoderVideoExtension",
    "Microsoft.Windows.ShellExperienceHost", "Microsoft.Windows.StartMenuExperienceHost", "MicrosoftWindows.Client.CBS", "MicrosoftWindows.Client.Core", "MicrosoftWindows.Client.FileExp", "Microsoft.Windows.CloudExperienceHost", "Microsoft.AAD.BrokerPlugin", "Microsoft.AccountsControl", "Microsoft.LockApp", "Microsoft.CredDialogHost", "windows.immersivecontrolpanel", "Microsoft.Win32WebViewHost", "Microsoft.MicrosoftEdge", "Microsoft.LanguageExperiencePack", "Microsoft.GamingServices",
];

/// Apps that others lean on. They have an entry of their own that says so, and stand in no list of programs.
pub const LAST: &[&str] = &["Microsoft.WindowsStore", "Microsoft.WindowsTerminal", "Microsoft.XboxIdentityProvider", "Microsoft.Xbox.TCUI"];

/// Places in the registry, in small letters.
pub const KEYS: &[&str] = &[
    r"system\currentcontrolset\control\lsa", r"system\currentcontrolset\control\safeboot", r"system\currentcontrolset\services\", r"software\microsoft\windows nt\currentversion\winlogon", r"software\microsoft\windows nt\currentversion\image file execution options",
    r"software\policies\microsoft\windows\windowsupdate\au|noautoupdate", r"software\policies\microsoft\windows\windowsupdate|disablewindowsupdateaccess", r"software\policies\microsoft\windows\windowsupdate|wuserver",
    r"software\policies\microsoft\windows defender|disableantispyware", r"software\policies\microsoft\windows defender\real-time protection", r"software\microsoft\windows\currentversion\policies\system|enablelua", r"software\policies\microsoft\windowsstore",
    // Warnings about bad downloads, and the question before something gets administrator rights
    "smartscreen", r"policies\system|consentpromptbehavioradmin", r"policies\system|promptonsecuredesktop", r"software\policies\microsoft\windows defender security center", "|savezoneinformation", "|scanwithantivirus",
];

/// What takes something away that people count on. An entry with one of these has to carry a red line.
#[cfg(test)]
pub const CAREFUL: &[&str] = &["service|spooler", "service|wsearch", "service|termservice", "deviceguard", "nt\\systemrestore|disablesr", "|preventdeviceencryption", "|maintenancedisabled", "|submitsamplesconsent", "pushnotifications|toastenabled", "|windowarrangementactive", "|nostartmenumoreprograms", r"accessibility\keyboard response", r"accessibility\highcontrast"];
#[cfg(test)]
pub fn careful(what: &str) -> bool { let w = what.to_lowercase(); CAREFUL.iter().any(|c| w.contains(c)) }

pub fn service(name: &str) -> bool { SERVICES.iter().any(|s| s.eq_ignore_ascii_case(name)) }
pub fn app(name: &str) -> bool { let n = name.to_lowercase(); APPS.iter().any(|a| n.starts_with(&a.to_lowercase())) }
pub fn last(name: &str) -> bool { let n = name.to_lowercase(); LAST.iter().any(|a| n.starts_with(&a.to_lowercase())) }
pub fn key(path: &str, name: &str) -> bool { let k = format!("{path}|{name}").to_lowercase(); KEYS.iter().any(|x| k.contains(x)) }
