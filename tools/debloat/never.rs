//! Things Hyper never touches. Checked by tests and again by the engine before each step.

/// Updates, Store, sign-in, security, network, audio, core services
pub const SERVICES: &[&str] = &[
    "wuauserv", "UsoSvc", "WaaSMedicSvc", "BITS", "DoSvc", "TrustedInstaller", "msiserver", "CryptSvc", "AppXSvc", "ClipSVC", "LicenseManager", "InstallService", "StateRepository", "AppReadiness", "camsvc",
    "wlidsvc", "TokenBroker", "VaultSvc", "NgcSvc", "NgcCtnrSvc", "KeyIso", "SamSs", "Netlogon", "ProfSvc", "UserManager", "gpsvc", "WbioSrvc",
    "WinDefend", "WdNisSvc", "Sense", "SecurityHealthService", "wscsvc", "mpssvc", "BFE", "webthreatdefsvc",
    "RpcSs", "RpcEptMapper", "DcomLaunch", "LSM", "Schedule", "EventLog", "EventSystem", "PlugPlay", "Power", "Winmgmt", "SystemEventsBroker", "TimeBrokerSvc", "BrokerInfrastructure", "CoreMessagingRegistrar", "Themes", "FontCache", "W32Time", "sppsvc",
    "Dhcp", "Dnscache", "nsi", "NlaSvc", "netprofm", "WlanSvc", "Wcmsvc", "WinHttpAutoProxySvc", "bthserv", "BTAGService", "DeviceAssociationService",
    "Audiosrv", "AudioEndpointBuilder", "DispBrokerDesktopSvc", "hidserv", "TabletInputService", "TextInputManagementService", "vgc", "EasyAntiCheat", "BEService",
];

/// Package name prefixes
pub const APPS: &[&str] = &[
    "Microsoft.StorePurchaseApp", "Microsoft.DesktopAppInstaller", "Microsoft.Services.Store", "Microsoft.SecHealthUI", "Microsoft.VCLibs", "Microsoft.UI.Xaml", "Microsoft.NET.Native", "Microsoft.WindowsAppRuntime", "MicrosoftCorporationII.WinAppRuntime",
    "Microsoft.HEIFImageExtension", "Microsoft.HEVCVideoExtension", "Microsoft.AV1VideoExtension", "Microsoft.VP9VideoExtensions", "Microsoft.WebMediaExtensions", "Microsoft.WebpImageExtension", "Microsoft.RawImageExtension", "Microsoft.MPEG2VideoExtension", "Microsoft.AVCEncoderVideoExtension",
    "Microsoft.Windows.ShellExperienceHost", "Microsoft.Windows.StartMenuExperienceHost", "MicrosoftWindows.Client.CBS", "MicrosoftWindows.Client.Core", "MicrosoftWindows.Client.FileExp", "Microsoft.Windows.CloudExperienceHost", "Microsoft.AAD.BrokerPlugin", "Microsoft.AccountsControl", "Microsoft.LockApp", "Microsoft.CredDialogHost", "windows.immersivecontrolpanel", "Microsoft.Win32WebViewHost", "Microsoft.MicrosoftEdge", "Microsoft.LanguageExperiencePack",
];

/// Apps that others depend on. Separate entries, not in any list of apps.
pub const LAST: &[&str] = &["Microsoft.WindowsStore", "Microsoft.WindowsTerminal", "Microsoft.XboxIdentityProvider", "Microsoft.Xbox.TCUI", "Microsoft.GamingServices"];

/// Folders of tasks below \Microsoft\Windows, lower case: updates, repair, protection, sign-in, drivers, network, clock, Store
pub const TASKS: &[&str] = &[
    "windowsupdate", "updateorchestrator", "updateassistant", "waasmedic", "servicing", "installservice", "appxdeploymentclient", "staterepository", "windowsupdaterecovery", "chkdsk", "registry", "systemrestore", "defrag",
    "windows defender", "exploitguard", "windows filtering platform", "bitlocker", "tpm", "certificateservicesclient", "active directory rights management services client", "encryptedfilesystem", "devicedirectoryclient", "hello face", "user profile service", "workplace join", "softwareprotectionplatform", "subscription", "license manager",
    "plug and play", "device setup", "directx", "bluetooth", "printing", "multimedia", "wlansvc", "wwansvc", "wcm", "netcfg", "nettrace", "tcpip", "wininet", "networkaccessprotection", "time synchronization", "time zone", "textservicesframework", "taskscheduler", "task manager", "management",
];
/// Tasks of Defender that the entry `security.defender` may switch off, lower case
pub const RISKY_TASKS: &str = r"\microsoft\windows\windows defender\windows defender ";

/// Lower case
pub const KEYS: &[&str] = &[
    r"system\currentcontrolset\control\lsa", r"system\currentcontrolset\control\safeboot", r"system\currentcontrolset\services\", r"software\microsoft\windows nt\currentversion\winlogon", r"software\microsoft\windows nt\currentversion\image file execution options",
    r"software\policies\microsoft\windows\windowsupdate\au|noautoupdate", r"software\policies\microsoft\windows\windowsupdate|disablewindowsupdateaccess", r"software\policies\microsoft\windows\windowsupdate|wuserver",
    r"software\policies\microsoft\windows defender|disableantispyware", r"software\policies\microsoft\windows defender\real-time protection", r"software\microsoft\windows\currentversion\policies\system|enablelua", r"software\policies\microsoft\windowsstore",
    r"windowsupdate\ux\settings|pause", r"windowsupdate\ux\settings|flightsettingsmaxpausedays",
    // SmartScreen and UAC
    "smartscreen", r"policies\system|consentpromptbehavioradmin", r"policies\system|promptonsecuredesktop", r"software\policies\microsoft\windows defender security center", "|savezoneinformation", "|scanwithantivirus",
];

/// Exceptions for the group "security": exact values only, and each entry has to say that it isn't recommended
pub const RISKY: &[&str] = &[
    r"software\policies\microsoft\windows defender\real-time protection|disablerealtimemonitoring", r"software\policies\microsoft\windows defender\real-time protection|disablebehaviormonitoring", r"software\policies\microsoft\windows defender\real-time protection|disableonaccessprotection",
    r"software\policies\microsoft\windows defender\real-time protection|disableioavprotection", r"software\policies\microsoft\windows defender\real-time protection|disablescanonrealtimeenable",
    r"software\policies\microsoft\windows\system|enablesmartscreen", r"software\microsoft\windows\currentversion\explorer|smartscreenenabled", r"software\policies\microsoft\edge|smartscreenenabled",
    r"software\microsoft\windows\currentversion\policies\system|consentpromptbehavioradmin", r"software\microsoft\windows\currentversion\policies\system|promptonsecuredesktop",
    r"software\microsoft\windowsupdate\ux\settings|flightsettingsmaxpausedays", r"software\microsoft\windowsupdate\ux\settings|pauseupdatesstarttime", r"software\microsoft\windowsupdate\ux\settings|pauseupdatesexpirytime", r"software\microsoft\windowsupdate\ux\settings|pausefeatureupdatesstarttime", r"software\microsoft\windowsupdate\ux\settings|pausefeatureupdatesendtime", r"software\microsoft\windowsupdate\ux\settings|pausequalityupdatesstarttime", r"software\microsoft\windowsupdate\ux\settings|pausequalityupdatesendtime",
];

/// Changed by an earlier version, so it has to be possible to put them back
#[cfg(test)]
pub const ONCE: &[&str] = &[r"software\policies\microsoft\edge|smartscreenenabled"];

/// Services of SmartScreen, only for the group "security"
pub const RISKY_SERVICES: &[&str] = &["webthreatdefsvc", "webthreatdefusersvc"];

/// Entries that touch these must carry a red warning
#[cfg(test)]
pub const CAREFUL: &[&str] = &[r"ux\settings|pause", r"windows defender\real-time protection", "smartscreen", "|consentpromptbehavioradmin", "|promptonsecuredesktop", "service|spooler", "service|lanmanworkstation", "service|rasman", "service|wsearch", "service|termservice", "deviceguard", "nt\\systemrestore|disablesr", "|preventdeviceencryption", "|submitsamplesconsent", "pushnotifications|toastenabled", "|windowarrangementactive", "|nostartmenumoreprograms"];
#[cfg(test)]
pub fn careful(what: &str) -> bool { let w = what.to_lowercase(); CAREFUL.iter().any(|c| w.contains(c)) }

pub fn service(name: &str) -> bool { !RISKY_SERVICES.contains(&name) && SERVICES.iter().any(|s| s.eq_ignore_ascii_case(name)) }
pub fn task(path: &str) -> bool { let p = path.to_lowercase(); !p.starts_with(RISKY_TASKS) && p.strip_prefix(r"\microsoft\windows\").is_some_and(|r| TASKS.iter().any(|t| r.strip_prefix(t).is_some_and(|r| r.starts_with('\\')))) }
pub fn app(name: &str) -> bool { let n = name.to_lowercase(); APPS.iter().any(|a| n.starts_with(&a.to_lowercase())) }
pub fn last(name: &str) -> bool { let n = name.to_lowercase(); LAST.iter().any(|a| n.starts_with(&a.to_lowercase())) }
pub fn risky(path: &str, name: &str) -> bool { let k = format!("{path}|{name}").to_lowercase(); RISKY.contains(&k.as_str()) }
pub fn key(path: &str, name: &str) -> bool { let k = format!("{path}|{name}").to_lowercase(); KEYS.iter().any(|x| k.contains(x)) && !risky(path, name) }
