use std::ffi::c_void;

// JNI function table slots from the JNI specification.
unsafe fn java_string(env: *mut *const *const c_void, value: *mut c_void) -> String {
    if value.is_null() { return String::new(); }
    type Length = unsafe extern "system" fn(*mut *const *const c_void, *mut c_void) -> i32;
    type Get = unsafe extern "system" fn(*mut *const *const c_void, *mut c_void, *mut u8) -> *const u16;
    type Release = unsafe extern "system" fn(*mut *const *const c_void, *mut c_void, *const u16);
    let length: Length = std::mem::transmute(*(*env).add(164));
    let get: Get = std::mem::transmute(*(*env).add(165));
    let release: Release = std::mem::transmute(*(*env).add(166));
    let len = length(env, value);
    if len <= 0 { return String::new(); }
    let chars = get(env, value, std::ptr::null_mut());
    if chars.is_null() { return String::new(); }
    let result = String::from_utf16_lossy(std::slice::from_raw_parts(chars, len as usize));
    release(env, value, chars);
    result
}

#[no_mangle]
pub unsafe extern "system" fn Java_org_windowbridge_home_HomeActivity_nativeMatches(
    env: *mut *const *const c_void,
    _class: *mut c_void,
    label: *mut c_void,
    query: *mut c_void,
) -> u8 {
    let label = java_string(env, label).to_lowercase();
    let query = java_string(env, query).trim().to_lowercase();
    label.contains(&query) as u8
}
