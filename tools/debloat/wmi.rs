//! Asks parts of Windows that can only be reached through WMI. Needs COM.
use windows::{
    Win32::{Foundation::E_FAIL, System::{Com::*, Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE}, Variant::*, Wmi::*}},
    core::{BSTR, HSTRING, PCWSTR, Result, w},
};

pub struct Place(IWbemServices);
impl Place {
    pub fn open(name: &str) -> Result<Place> {
        unsafe {
            let (l, no): (IWbemLocator, _) = (CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?, BSTR::new());
            let s = l.ConnectServer(&BSTR::from(name), &no, &no, &no, 0, &no, None)?;
            CoSetProxyBlanket(&s, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
            Ok(Place(s))
        }
    }
    /// All objects of a class
    pub fn all(&self, class: &str) -> Result<Vec<IWbemClassObject>> {
        let mut l = vec![];
        unsafe {
            let e = self.0.CreateInstanceEnum(&BSTR::from(class), WBEM_GENERIC_FLAG_TYPE(WBEM_FLAG_FORWARD_ONLY.0 | WBEM_FLAG_RETURN_IMMEDIATELY.0), None)?;
            loop {
                let (mut o, mut n) = ([None], 0);
                e.Next(10_000, &mut o, &mut n).ok()?;
                let Some(o) = o[0].take() else { return Ok(l) };
                l.push(o);
            }
        }
    }
    /// A call of a method that belongs to the class itself, before it is sent
    pub fn form(&self, class: &str, method: &str, values: &[(PCWSTR, VARIANT)]) -> Result<IWbemClassObject> {
        unsafe {
            let (mut c, mut form) = (None, None);
            self.0.GetObject(&BSTR::from(class), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut c), None)?;
            c.ok_or(E_FAIL)?.GetMethod(&HSTRING::from(method), 0, &mut form, std::ptr::null_mut())?;
            let f = form.ok_or(E_FAIL)?.SpawnInstance(0)?;
            for (n, v) in values { f.Put(*n, 0, v, 0)?; }
            Ok(f)
        }
    }
    /// What it returned, 0 is good
    pub fn call(&self, class: &str, method: &str, values: &[(PCWSTR, VARIANT)]) -> Result<u32> {
        unsafe {
            let (form, mut out) = (self.form(class, method, values)?, None);
            self.0.ExecMethod(&BSTR::from(class), &BSTR::from(method), WBEM_GENERIC_FLAG_TYPE(0), None, &form, Some(&mut out), None)?;
            Ok(out.map_or(0, |o| VariantToUInt32WithDefault(&get(&o, w!("ReturnValue")).unwrap_or_default(), 0)))
        }
    }
}
pub fn get(o: &IWbemClassObject, name: PCWSTR) -> Result<VARIANT> { let mut v = VARIANT::default(); unsafe { o.Get(name, 0, &mut v, None, None)?; } Ok(v) }
