//! The browser engine of Windows (WebView2), called without a library in between. The numbers are places in Microsoft's tables of functions, taken from WebView2.idl 1.0.4443.33, which has a BSD licence (see THIRD-PARTY.md).
//! The engine itself is not part of AntiBloat. Windows has it, and Microsoft keeps it up to date.
use std::{ffi::c_void, ptr::null_mut, sync::atomic::{AtomicU32, Ordering::SeqCst}};
use windows::{Win32::{Foundation::*, System::{Com::{CoTaskMemFree, IStream}, LibraryLoader::*}}, core::{BOOL, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Result, s}};

/// Something the engine calls: every kind of it looks the same from here. In events `a` is the page and `b` what goes along, in answers `a` is the result and `b` what was asked for.
#[repr(C)]
struct Handler { table: *const Table, count: AtomicU32, id: GUID, f: Box<dyn Fn(usize, usize)> }
#[repr(C)]
struct Table { ask: unsafe extern "system" fn(*mut Handler, *const GUID, *mut *mut c_void) -> HRESULT, more: unsafe extern "system" fn(*mut Handler) -> u32, less: unsafe extern "system" fn(*mut Handler) -> u32, call: unsafe extern "system" fn(*mut Handler, usize, usize) -> HRESULT }
static TABLE: Table = Table { ask, more, less, call };
// Safety of all four: the engine passes the pointer that `handler` gave it, and only on the thread of the window
unsafe extern "system" fn ask(h: *mut Handler, id: *const GUID, to: *mut *mut c_void) -> HRESULT { unsafe { if to.is_null() { return E_POINTER; }
    if *id == IUnknown::IID || *id == (*h).id { more(h); *to = h as _; S_OK } else { *to = null_mut(); E_NOINTERFACE } } }
unsafe extern "system" fn more(h: *mut Handler) -> u32 { unsafe { (*h).count.fetch_add(1, SeqCst) + 1 } }
unsafe extern "system" fn less(h: *mut Handler) -> u32 { unsafe { let n = (*h).count.fetch_sub(1, SeqCst) - 1; if n == 0 { drop(Box::from_raw(h)); } n } }
unsafe extern "system" fn call(h: *mut Handler, a: usize, b: usize) -> HRESULT { unsafe { ((*h).f)(a, b); } S_OK }
/// Owned by us until it is dropped, the engine keeps its own share
struct Given(*mut Handler);
impl Drop for Given { fn drop(&mut self) { unsafe { less(self.0); } } }
fn handler(id: GUID, f: impl Fn(usize, usize) + 'static) -> Given { Given(Box::into_raw(Box::new(Handler { table: &TABLE, count: AtomicU32::new(1), id, f: Box::new(f) }))) }

/// What goes in: how it is kept during the call, and what the engine sees of it
pub trait In { type Keep; type Raw; fn keep(self) -> Self::Keep; fn raw(k: &Self::Keep) -> Self::Raw; }
macro_rules! same { ($($t:ty),*) => { $(impl In for $t { type Keep = $t; type Raw = $t; fn keep(self) -> $t { self } fn raw(k: &$t) -> $t { *k } })* } }
same!(i32, u32, f64, HWND, RECT);
impl In for bool { type Keep = BOOL; type Raw = BOOL; fn keep(self) -> BOOL { self.into() } fn raw(k: &BOOL) -> BOOL { *k } }
impl In for &str { type Keep = HSTRING; type Raw = PCWSTR; fn keep(self) -> HSTRING { HSTRING::from(self) } fn raw(k: &HSTRING) -> PCWSTR { PCWSTR(k.as_ptr()) } }
impl In for Option<&IStream> { type Keep = Option<IStream>; type Raw = *mut c_void; fn keep(self) -> Option<IStream> { self.cloned() } fn raw(k: &Option<IStream>) -> *mut c_void { k.as_ref().map_or(null_mut(), |s| s.as_raw()) } }
/// What comes out
pub trait Out: Sized { type Raw; fn none() -> Self::Raw; unsafe fn take(r: Self::Raw) -> Result<Self>; }
macro_rules! plain { ($($t:ty),*) => { $(impl Out for $t { type Raw = $t; fn none() -> $t { Default::default() } unsafe fn take(r: $t) -> Result<$t> { Ok(r) } })* } }
plain!(i32, u32, i64, u64, f64);
impl Out for bool { type Raw = BOOL; fn none() -> BOOL { BOOL(0) } unsafe fn take(r: BOOL) -> Result<bool> { Ok(r.as_bool()) } }
impl Out for String { type Raw = PWSTR; fn none() -> PWSTR { PWSTR::null() } unsafe fn take(r: PWSTR) -> Result<String> { if r.is_null() { return Ok(String::new()); }
    unsafe { let s = r.to_string().unwrap_or_default(); CoTaskMemFree(Some(r.0 as _)); Ok(s) } } }

macro_rules! arg { ($h:ident, $id:literal, $v:expr) => { let $h = handler(GUID::try_from($id).unwrap_or_default(), $v); }; }
macro_rules! one {
    // Something that is called back later is always the last one
    ($slot:literal $name:ident ($($a:ident: $t:ty),*) then $id:literal event) => { #[allow(dead_code)] pub fn $name(&self, $($a: $t,)* f: impl Fn(usize, usize) + 'static) -> Result<()> { arg!(h, $id, f); let mut t = 0i64; $(let $a = <$t as In>::keep($a);)* unsafe { let c: unsafe extern "system" fn(*mut c_void, $(<$t as In>::Raw,)* *mut Handler, *mut i64) -> HRESULT = std::mem::transmute(self.place($slot)); c(self.0.as_raw(), $(<$t as In>::raw(&$a),)* h.0, &mut t).ok() } } };
    ($slot:literal $name:ident ($($a:ident: $t:ty),*) then $id:literal) => { #[allow(dead_code)] pub fn $name(&self, $($a: $t,)* f: impl Fn(usize, usize) + 'static) -> Result<()> { arg!(h, $id, f); $(let $a = <$t as In>::keep($a);)* unsafe { let c: unsafe extern "system" fn(*mut c_void, $(<$t as In>::Raw,)* *mut Handler) -> HRESULT = std::mem::transmute(self.place($slot)); c(self.0.as_raw(), $(<$t as In>::raw(&$a),)* h.0).ok() } } };
    ($slot:literal $name:ident ($($a:ident: $t:ty),*) $r:ty) => { #[allow(dead_code)] pub fn $name(&self, $($a: $t),*) -> Result<$r> { $(let $a = <$t as In>::keep($a);)* unsafe { let mut o = <$r as Out>::none(); let c: unsafe extern "system" fn(*mut c_void, $(<$t as In>::Raw,)* *mut <$r as Out>::Raw) -> HRESULT = std::mem::transmute(self.place($slot)); c(self.0.as_raw(), $(<$t as In>::raw(&$a),)* &mut o).ok()?; <$r as Out>::take(o) } } };
    ($slot:literal $name:ident ($($a:ident: $t:ty),*)) => { #[allow(dead_code)] pub fn $name(&self, $($a: $t),*) -> Result<()> { $(let $a = <$t as In>::keep($a);)* unsafe { let c: unsafe extern "system" fn(*mut c_void, $(<$t as In>::Raw),*) -> HRESULT = std::mem::transmute(self.place($slot)); c(self.0.as_raw(), $(<$t as In>::raw(&$a)),*).ok() } } };
}
/// One kind of object of the engine. Safety: number and types of each function are those of Microsoft's description, and whoever has the object asked for exactly this kind of it.
macro_rules! com { ($n:ident $id:literal { $($slot:literal $name:ident ($($a:ident: $t:ty),*) $(-> $r:ty)? $(=> $then:literal $($event:ident)?)?;)* }) => {
    #[derive(Clone, Debug)] pub struct $n(IUnknown);
    impl $n {
        /// From a pointer the engine lends us
        #[allow(dead_code)] pub fn of(raw: usize) -> Result<$n> { unsafe { let r = raw as *mut c_void; $n::from(IUnknown::from_raw_borrowed(&r).ok_or(E_POINTER)?) } }
        fn from(u: &IUnknown) -> Result<$n> { unsafe { let mut o = null_mut(); u.query(&GUID::try_from($id).unwrap_or_default(), &mut o).ok()?; Ok($n(IUnknown::from_raw(o))) } }
        fn place(&self, n: usize) -> *const c_void { unsafe { *(*(self.0.as_raw() as *const *const *const c_void)).add(n) } }
        $(one! { $slot $name ($($a: $t),*) $($r)? $(then $then $($event)?)? })*
    }
    impl Out for $n { type Raw = *mut c_void; fn none() -> *mut c_void { null_mut() } unsafe fn take(r: *mut c_void) -> Result<$n> { unsafe { if r.is_null() { return Err(E_POINTER.into()); } $n::from(&IUnknown::from_raw(r)) } } }
    impl In for &$n { type Keep = $n; type Raw = *mut c_void; fn keep(self) -> $n { self.clone() } fn raw(k: &$n) -> *mut c_void { k.0.as_raw() } }
} }
com! { Env "2ac5ebfb-e654-5961-a667-7971885c7b27" {
    5 version() -> String; 6 on_new_browser_version_available() => "f9a2976e-d34e-44fc-adee-81b6b57ca914" event; 20 create_controller_options() -> Options;
    21 create_controller_with_options(parentwin: HWND, options: &Options) => "6c4819f3-c9b7-4260-8127-c9f5bde7f68c"; 29 create_find_options() -> FindOptions;
    12 on_browser_process_exited() => "fa504257-a216-4911-a860-fe8825712861" event;
    4 create_web_resource_response(stream: Option<&IStream>, statuscod: i32, reasonphr: &str, headers: &str) -> Response;
} }
com! { Options "12aae616-8ccb-44ec-bcb3-eb1831881635" {
    4 set_profile_name(value: &str); 6 set_is_in_private_mode_enabled(value: bool);
} }
com! { Controller "c979903e-d4ca-4228-92eb-47ee3fa96eab" {
    4 set_is_visible(isvisible: bool); 6 set_bounds(bounds: RECT); 7 zoom_factor() -> f64; 8 set_zoom_factor(zoomfacto: f64);
    9 on_zoom_factor_changed() => "b52d71d6-c4df-4543-a90c-64a3e60f38cb" event; 12 move_focus(reason: i32); 13 on_move_focus_requested() => "69035451-6dc7-4cb8-9bce-b2bd70ad289f" event;
    15 on_got_focus() => "05ea24bd-6452-4926-9014-4b82b498135d" event; 19 on_accelerator_key_pressed() => "b29c7e28-fa79-41a8-8e44-65811c76dcb2" event; 22 set_parent_window(parentwin: HWND);
    23 notify_parent_window_position_changed(); 24 close(); 25 core() -> Web; 27 set_default_background_color(value: u32);
} }
com! { Web "62e50381-5bf5-51a8-aae0-f20a3a9c8a90" {
    3 settings() -> Settings; 4 source() -> String; 5 navigate(uri: &str); 7 on_navigation_starting() => "9adbe429-f36d-432b-9ddc-f8881fbd76e3" event;
    11 on_source_changed() => "3c067f9f-5388-4772-8b48-79f7ef1ab37c" event; 13 on_history_changed() => "c79a420c-efd9-4058-9295-3e8b4bcab645" event;
    15 on_navigation_completed() => "d33a35bf-1c49-4f98-93ab-006e0533fe1c" event; 23 on_permission_requested() => "15e1c6a3-c72a-4df3-91d7-d097fbec6bfd" event;
    25 on_process_failed() => "79e0aea4-990b-42d9-aa1d-0fcc2e5bc7f1" event; 27 add_script_to_execute_on_document_created(javascrip: &str) => "b99369f3-9b11-47b5-bc6f-8e7895fcea17";
    29 execute_script(javascrip: &str) => "49511172-cc67-4bca-9923-137112f4c4cc";
    30 capture_preview(imageform: i32, stream: Option<&IStream>) => "697e05e9-3d8f-45fa-96f4-8ffe1ededaf5"; 31 reload();
    44 on_new_window_requested() => "d4c185fe-c81c-4989-97af-2d3fa7ab5651" event; 48 document_title() -> String;
    46 on_document_title_changed() => "f5f2b923-953e-4042-9f95-f3a118e1afd4" event; 43 stop(); 38 can_go_back() -> bool; 39 can_go_forward() -> bool; 40 go_back();
    41 go_forward(); 52 on_contains_full_screen_element_changed() => "e45d98b1-afef-45be-8baf-6c7728867f73" event; 54 contains_full_screen_element() -> bool;
    59 on_window_close_requested() => "5c19e9e0-092f-486b-affa-ca8231913039" event; 51 open_dev_tools_window();
    36 call_dev_tools_protocol_method(methodnam: &str, parameter: &str) => "5c4889f0-5ef6-4c5a-952c-d8f1b92d0574"; 64 on_dom_ready() => "4bac7e9c-199e-49ed-87ed-249303acf019" event;
    68 try_suspend() => "00f206a7-9d17-4605-91f6-4e8e4de192e3"; 69 resume(); 70 is_suspended() -> bool; 75 on_download_starting() => "efedc989-c396-41ca-83f7-07f845a55724" event;
    83 is_muted() -> bool; 84 set_is_muted(value: bool); 85 on_is_document_playing_audio_changed() => "5def109a-2f4b-49fa-b7f6-11c39e513328" event;
    87 is_document_playing_audio() -> bool; 100 on_context_menu_requested() => "04d3fe1d-ab87-42fb-a898-da241d35b63c" event; 104 status_bar_text() -> String;
    102 on_status_bar_text_changed() => "a5e3b0d0-10df-4156-bfad-3b43867acac6" event; 105 profile() -> Profile; 109 on_favicon_changed() => "2913da94-833d-4de0-8dca-900fc524a1a4" event;
    112 get_favicon(format: i32) => "a2508329-7da8-49d7-8c05-fa125e4aee8d"; 117 on_launching_external_uri_scheme() => "74f712e0-8165-43a9-a13f-0cce597e75df" event;
    120 set_memory_usage_target_level(value: i32); 135 find() -> Find; 9 on_content_loading() => "364471e7-f2be-4910-bdba-d72077d51c4b" event;
    55 on_web_resource_requested() => "ab00b74c-15f1-4646-80e8-e76341d25d71" event;
    123 add_web_resource_requested_filter_with_request_source_kinds(uri: &str, resourcec: i32, requestso: i32);
} }
com! { Settings "0528a73b-e92d-49f4-927a-e547dddaa37d" {
    6 set_is_web_message_enabled(iswebmess: bool); 10 set_is_status_bar_enabled(isstatusb: bool); 12 set_are_dev_tools_enabled(aredevtoo: bool);
    16 set_are_host_objects_allowed(allowed: bool); 18 set_is_zoom_control_enabled(enabled: bool); 20 set_is_built_in_error_page_enabled(enabled: bool); 21 user_agent() -> String;
    24 set_are_browser_accelerator_keys_enabled(value: bool); 32 set_is_swipe_navigation_enabled(value: bool); 34 set_hidden_pdf_toolbar_items(value: i32);
    36 set_is_reputation_checking_required(value: bool); 35 is_reputation_checking_required() -> bool;
} }
com! { Profile "fbf70c2f-eb1f-4383-85a0-163e92044011" {
    7 set_default_download_folder_path(value: &str); 9 set_preferred_color_scheme(value: i32); 10 clear_browsing_data(datakinds: i32) => "e9710a06-1d1d-49b2-8234-226f35846ae5";
    11 clear_browsing_data_in_time_range(datakinds: i32, starttime: f64, endtime: f64) => "e9710a06-1d1d-49b2-8234-226f35846ae5";
    14 set_preferred_tracking_prevention_level(value: i32); 19 set_is_password_autosave_enabled(value: bool); 21 set_is_general_autofill_enabled(value: bool);
    22 add_browser_extension(extension: &str) => "df1aab27-82b9-4ab6-aae8-017a49398c14"; 23 get_browser_extensions() => "fce16a1c-f107-4601-8b75-fc4940ae25d0";
    15 set_permission_state(permissio: i32, origin: &str, state: i32) => "fc77fb30-9c9e-4076-b8c7-7644a703ca1b";
} }
com! { Extension "7EF7FFA0-FAC5-462C-B189-3D9EDBE575DA" {
    3 id() -> String; 4 name() -> String; 5 remove() => "8e41909a-9b18-4bb1-8cdf-930f467a50be"; 6 is_enabled() -> bool;
    7 enable(isenabled: bool) => "30c186ce-7fad-421f-a3bc-a8eaf071ddb8";
} }
com! { Extensions "2ef3d2dc-bd5f-4f4d-90af-fd67798f0c2f" {
    3 count() -> u32; 4 get_value_at_index(index: u32) -> Extension;
} }
com! { Find "a3ec0f5f-ddbc-54ed-8546-af75a785b9a6" {
    3 active_match_index() -> i32; 4 match_count() -> i32; 5 on_active_match_index_changed() => "0054f514-9a8e-5876-aed5-30b37f8c86a5" event;
    7 on_match_count_changed() => "da0d6827-4254-5b10-a6d9-412076afc9f3" event; 9 start(options: &FindOptions) => "6a90ecaf-44b0-5bd9-8f07-1967e17be9fb"; 10 find_next();
    11 find_previous(); 12 stop();
} }
com! { FindOptions "e82e3b2b-a4af-5bc6-94c6-18b44157a16c" {
    4 set_find_term(value: &str); 6 set_is_case_sensitive(value: bool); 8 set_should_highlight_all_matches(value: bool); 12 set_suppress_default_find_dialog(value: bool);
} }
com! { Starting "5b495469-e119-438a-9b18-7604f25f2e49" {
    3 uri() -> String; 4 is_user_initiated() -> bool; 5 is_redirected() -> bool; 8 set_cancel(cancel: bool); 9 navigation_id() -> u64;
} }
com! { Completed "fdf8b738-ee1e-4db2-a329-8d7d7b74d792" {
    3 is_success() -> bool; 4 web_error_status() -> i32; 5 navigation_id() -> u64; 6 http_status_code() -> i32;
} }
com! { Permission "e61670bc-3dce-4177-86d2-c629ae3cb6ac" {
    3 uri() -> String; 4 permission_kind() -> i32; 5 is_user_initiated() -> bool; 7 set_state(state: i32); 8 get_deferral() -> Deferral; 10 set_handled(value: bool);
    12 set_saves_in_profile(value: bool);
} }
com! { Popup "34acb11c-fc37-4418-9132-f9c21d1eafb9" {
    3 uri() -> String; 4 set_new_window(new_windo: &Web); 6 set_handled(handled: bool); 8 is_user_initiated() -> bool; 9 get_deferral() -> Deferral;
} }
com! { Key "03b2c8c8-7799-4e34-bd66-ed26aa85f2bf" {
    3 key_event_kind() -> i32; 4 virtual_key() -> u32; 8 set_handled(handled: bool); 10 set_is_browser_accelerator_key_enabled(value: bool);
} }
com! { Fetch "e99bbe21-43e9-4544-a732-282764eafa60" {
    3 download_operation() -> Download; 5 set_cancel(cancel: bool); 6 result_file_path() -> String; 7 set_result_file_path(resultfil: &str); 9 set_handled(handled: bool);
    10 get_deferral() -> Deferral;
} }
com! { Download "3d6b6cf2-afe1-44c7-a995-c65117714336" {
    3 on_bytes_received_changed() => "828e8ab6-d94c-4264-9cef-5217170d6251" event; 7 on_state_changed() => "81336594-7ede-4ba9-bf71-acf0a95b58dd" event; 9 uri() -> String;
    12 total_bytes_to_receive() -> i64; 13 bytes_received() -> i64; 15 result_file_path() -> String; 16 state() -> i32; 17 interrupt_reason() -> i32; 18 cancel();
    19 pause(); 20 resume(); 21 can_resume() -> bool;
} }
com! { Menu "a1d309ee-c03f-11eb-8529-0242ac130003" {
    3 menu_items() -> MenuItems; 6 set_selected_command_id(value: i32); 8 set_handled(value: bool); 10 get_deferral() -> Deferral;
} }
com! { MenuItems "f562a2f5-c415-45cf-b909-d4b7c1e276d3" {
    3 count() -> u32; 4 get_value_at_index(index: u32) -> MenuItem;
} }
com! { MenuItem "7aed49e3-a93f-497a-811c-749c6b6b6c65" {
    3 name() -> String; 4 label() -> String; 5 command_id() -> i32; 8 kind() -> i32; 10 is_enabled() -> bool; 12 is_checked() -> bool; 13 children() -> MenuItems;
} }
com! { Failed "8155a9a4-1474-4a86-8cae-151b0fa6b8ca" {
    3 process_failed_kind() -> i32;
} }
com! { External "07D1A6C3-7175-4BA1-9306-E593CA07E46C" {
    3 uri() -> String; 4 initiating_origin() -> String; 5 is_user_initiated() -> bool; 7 set_cancel(value: bool); 8 get_deferral() -> Deferral;
} }
com! { Deferral "c10e7f7b-b585-46f0-a623-8befbf3e4ee0" {
    3 complete();
} }
com! { Ask "453e667f-12c7-49d4-be6d-ddbe7956f57a" {
    3 request() -> Request; 5 set_response(response: &Response); 7 resource_context() -> i32;
} }
com! { Request "97055cd4-512c-4264-8b5f-e3f446cea6a5" {
    3 uri() -> String;
} }
com! { Response "aafcc94f-fa27-48fd-97df-830ef75aaec9" {
    6 status_code() -> i32;
} }
com! { Leaves "2d6aa13b-3839-4a15-92fc-d88b3c0d9c9d" {
    3 reason() -> i32; 5 set_handled(value: bool);
} }

/// How the engine is started
#[windows::core::interface("2fde08a8-1e9a-4766-8c05-95a9ceb9d1c5")]
unsafe trait IStart: IUnknown {
    fn arguments(&self, to: *mut PWSTR) -> HRESULT; fn set_arguments(&self, v: PCWSTR) -> HRESULT; fn language(&self, to: *mut PWSTR) -> HRESULT; fn set_language(&self, v: PCWSTR) -> HRESULT;
    fn version(&self, to: *mut PWSTR) -> HRESULT; fn set_version(&self, v: PCWSTR) -> HRESULT; fn sign_on(&self, to: *mut BOOL) -> HRESULT; fn set_sign_on(&self, v: BOOL) -> HRESULT;
}
#[windows::core::interface("4a5c436e-a9e3-4a2e-89c3-910d3513f5cc")]
unsafe trait IStartReports: IUnknown { fn own(&self, to: *mut BOOL) -> HRESULT; fn set_own(&self, v: BOOL) -> HRESULT; }
#[windows::core::interface("0ae35d64-c47f-4464-814e-259c345d1501")]
unsafe trait IStartTracking: IUnknown { fn against(&self, to: *mut BOOL) -> HRESULT; fn set_against(&self, v: BOOL) -> HRESULT; }
#[windows::core::interface("57d29cc3-c84f-42a0-b0e2-effbd5e179de")]
unsafe trait IStartExtensions: IUnknown { fn on(&self, to: *mut BOOL) -> HRESULT; fn set_on(&self, v: BOOL) -> HRESULT; }
#[windows::core::implement(IStart, IStartReports, IStartTracking, IStartExtensions)]
struct Start;
/// The engine frees it with CoTaskMemFree
fn given(s: &str, to: *mut PWSTR) -> HRESULT { unsafe { let u: Vec<u16> = s.encode_utf16().chain([0]).collect(); let p = windows::Win32::System::Com::CoTaskMemAlloc(u.len() * 2) as *mut u16; if p.is_null() { return E_OUTOFMEMORY; } std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len()); *to = PWSTR(p); S_OK } }
fn says(v: bool, to: *mut BOOL) -> HRESULT { unsafe { *to = v.into(); } S_OK }
impl IStart_Impl for Start_Impl {
    unsafe fn arguments(&self, to: *mut PWSTR) -> HRESULT { given(ARGUMENTS, to) } unsafe fn set_arguments(&self, _: PCWSTR) -> HRESULT { S_OK }
    unsafe fn language(&self, to: *mut PWSTR) -> HRESULT { given("", to) } unsafe fn set_language(&self, _: PCWSTR) -> HRESULT { S_OK }
    unsafe fn version(&self, to: *mut PWSTR) -> HRESULT { given("120.0.2210.55", to) } unsafe fn set_version(&self, _: PCWSTR) -> HRESULT { S_OK }
    // Nobody is signed in to a site with the account of Windows
    unsafe fn sign_on(&self, to: *mut BOOL) -> HRESULT { says(false, to) } unsafe fn set_sign_on(&self, _: BOOL) -> HRESULT { S_OK }
}
// Reports about crashes stay on this PC
impl IStartReports_Impl for Start_Impl { unsafe fn own(&self, to: *mut BOOL) -> HRESULT { says(true, to) } unsafe fn set_own(&self, _: BOOL) -> HRESULT { S_OK } }
impl IStartTracking_Impl for Start_Impl { unsafe fn against(&self, to: *mut BOOL) -> HRESULT { says(true, to) } unsafe fn set_against(&self, _: BOOL) -> HRESULT { S_OK } }
impl IStartExtensions_Impl for Start_Impl { unsafe fn on(&self, to: *mut BOOL) -> HRESULT { says(true, to) } unsafe fn set_on(&self, _: BOOL) -> HRESULT { S_OK } }
/// WebRTC tells sites only the address they see anyway, not the one behind a VPN
const ARGUMENTS: &str = "--force-webrtc-ip-handling-policy=default_public_interface_only --disable-features=msEdgeShoppingUI,msWalletCheckout";

const RUNTIME: &str = r"Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
/// Folder and version of the engine
pub fn installed() -> Option<(std::path::PathBuf, String)> {
    use crate::sys::reg::{Root, string};
    [(Root::Machine, r"SOFTWARE\WOW6432Node\"), (Root::Machine, r"SOFTWARE\"), (Root::User, r"Software\")].iter().find_map(|(r, p)| { let k = format!("{p}{RUNTIME}"); let (v, d) = (string(*r, &k, "pv")?, string(*r, &k, "location")?); let f = std::path::Path::new(&d).join(&v); (v != "0.0.0.0" && f.join(LIBRARY).is_file()).then_some((f, v)) })
}
#[cfg(target_arch = "x86_64")]
const LIBRARY: &str = r"EBWebView\x64\EmbeddedBrowserWebView.dll";
#[cfg(target_arch = "aarch64")]
const LIBRARY: &str = r"EBWebView\arm64\EmbeddedBrowserWebView.dll";
/// Starts the engine with everything it keeps in `home`. `then` comes later through the messages of this thread.
pub fn start(home: &str, then: impl Fn(Result<Env>) + 'static) -> Result<()> {
    let (folder, _) = installed().ok_or_else(|| windows::core::Error::from(ERROR_PRODUCT_UNINSTALLED))?;
    type Create = unsafe extern "system" fn(bool, i32, PCWSTR, *mut c_void, *mut Handler) -> HRESULT;
    unsafe {
        // Only from the folder of Microsoft's installation, which needs administrator rights to change
        let lib = LoadLibraryExW(&HSTRING::from(folder.join(LIBRARY).as_path()), None, LOAD_WITH_ALTERED_SEARCH_PATH)?;
        let f: Create = std::mem::transmute(GetProcAddress(lib, s!("CreateWebViewEnvironmentWithOptionsInternal")).ok_or(E_NOINTERFACE)?);
        let h = handler(GUID::from_u128(0x4e8a3389_c9d8_4bd2_b6b5_124fee6cc14d), move |a, b| then(HRESULT(a as i32).ok().and_then(|_| Env::of(b))));
        let o: IStart = Start.into();
        f(true, 0, PCWSTR(HSTRING::from(home).as_ptr()), o.as_raw(), h.0).ok()
    }
}
/// What the engine says it went wrong with
pub fn result(a: usize) -> Result<()> { HRESULT(a as i32).ok() }
